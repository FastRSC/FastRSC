package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.persist.HostedMemory;

import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The hosted engine's link over a world with no game behind it: its frames each way, its seats' logins, records and
 * closes. A deliberate deviation (design §2, D-hosted-engine).
 */
class EngineLinkTest {

    private final List<NetEvent> events = new ArrayList<>();
    /** The reads of seats' memory asked for, each answered by the test. */
    private final List<java.util.function.Consumer<HostedMemory.Loaded>> reads = new ArrayList<>();
    private final List<EngineFrames.Frame> sent = new ArrayList<>();
    private boolean peerClosed;
    private int ordinals = 7;
    private final EngineLinks hub = new EngineLinks(line -> {});
    private final EngineWorld world = hub.attach(3, 640, events::add, () -> ordinals++, new EngineWorld.Hooks() {
        public int clientVersion() {
            return 10009;
        }

        public byte[] limits() {
            return new byte[0];
        }

        public boolean self(Connection c, int[] out) {
            int id = ((HostedSeat) c).id;
            if (id != 5 && id != 7) {
                return false;
            }
            out[0] = 12;
            out[1] = 130;
            out[2] = 650;
            out[3] = EngineFrames.WALKING;
            return true;
        }

        public void loadMemory(Connection c, java.util.function.Consumer<HostedMemory.Loaded> done) {
            reads.add(done);
        }

        public void reattach(Connection c, java.util.function.Consumer<Boolean> done) {
            done.accept(true);
        }

        public void log(String line) {}
    });
    /** The engine's end of the link's wire: its frames written, the world's read back. */
    private final HostedWire.EngineEnd engine = new HostedWire.EngineEnd();
    private final EngineLink link = hub.open(HostedWire.Trusted.grant(), new EngineLink.Peer() {
        public void write(byte[] bytes) {
            engine.feed(bytes, 0, bytes.length, sent::add);
        }

        public void close() {
            peerClosed = true;
        }
    }, -1, -1);

    private void feed(int type, EngineFrames.Out body) {
        byte[] f = engine.write(EngineFrames.frame(type, body.toByteArray()));
        // In two pieces, as a stream may bring it.
        link.feed(f, 0, 3);
        link.feed(f, 3, f.length - 3);
    }

    private void entry(int kind, int seat, EngineFrames.Out body) {
        byte[] b = body.toByteArray();
        feed(EngineFrames.COMMANDS, new EngineFrames.Out().u16(3).u32(1).u32(1).u8(kind).u32(seat).u16(b.length).bytes(b, 0, b.length));
    }

    private HostedSeat open(int seat) {
        feed(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL));
        entry(EngineFrames.OPEN, seat, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        return (HostedSeat) ((NetEvent.Accepted) events.getFirst()).connection();
    }

    @Test
    void a_hello_is_welcomed_with_the_worlds_and_their_ticks() {
        feed(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL));
        assertEquals(1, sent.size());
        assertEquals(EngineFrames.WELCOME, sent.getFirst().type());
        assertArrayEquals(new EngineFrames.Out().u16(EngineFrames.PROTOCOL).u16(1).u16(3).u32(640).u32(1).toByteArray(), sent.getFirst().body());
    }

    @Test
    void an_open_logs_in_as_a_bot_channel_with_the_token_in_the_passwords_place() {
        HostedSeat s = open(5);
        assertEquals(7, s.ordinal());
        assertTrue(s.hosted());
        assertTrue(s.botChannel());
        assertEquals("0.0.0.0", s.hostAddress(), "no address given nor wanted: one that names no host");
        NetEvent.Read login = assertInstanceOf(NetEvent.Read.class, events.get(1));
        assertEquals(0, login.frame().opcode());
        assertFalse(login.frame().joined());
        assertArrayEquals(java.util.Arrays.copyOfRange(BotTransport.loginFrame(10009, "alice", "Token", 0, new byte[0]), 3,
                BotTransport.loginFrame(10009, "alice", "Token", 0, new byte[0]).length), login.frame().payload());
    }

    @Test
    void the_login_answer_is_a_control_and_what_follows_the_seats_records_with_its_player() {
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40, 0, 5, 9, 1, 2});
        world.tickEnd(17, null);
        EngineFrames.In in = new EngineFrames.In(sent.getLast().body());
        assertEquals(EngineFrames.TICK, sent.getLast().type());
        assertEquals(3, in.u16());
        assertEquals(17, in.u32());
        assertEquals(1, in.u16());
        assertEquals(5, in.u32());
        assertEquals(EngineFrames.IN_WORLD | EngineFrames.WALKING, in.u8());
        assertEquals(12, in.u16());
        assertEquals(130, in.u16());
        assertEquals(650, in.u16());
        assertArrayEquals(new byte[] {0, 5, 9, 1, 2}, in.bytes((int) in.u32()));
        assertEquals(1, in.u16());
        assertEquals(EngineFrames.OPENED, in.u8());
        assertEquals(5, in.u32());
        assertEquals(0x40, in.u8());
        assertEquals(0, in.u8(), "no WORLD section with no feed");
        assertEquals(0, in.left());
    }

    @Test
    void a_command_is_the_seats_own_packet_once_it_is_in_the_world() {
        HostedSeat s = open(5);
        entry(EngineFrames.COMMAND, 5, new EngineFrames.Out().u8(1));
        assertEquals(2, events.size(), "nothing before the login's answer");
        s.write(new byte[] {(byte) 0x40});
        s.joined(true);
        entry(EngineFrames.COMMAND, 5, new EngineFrames.Out().u8(2).u16(130).u16(650).u8(0));
        NetEvent.Read r = assertInstanceOf(NetEvent.Read.class, events.getLast());
        assertTrue(r.frame().hosted());
        assertTrue(r.frame().joined());
        assertEquals(2, r.frame().opcode());
        assertArrayEquals(new byte[] {0, (byte) 130, 2, (byte) 138, 0}, r.frame().payload());
    }

    @Test
    void a_refusal_ends_the_seat_and_the_close_after_it_tells_the_engine_nothing_more() {
        HostedSeat s = open(9);
        s.write(new byte[] {4});
        s.close();
        assertInstanceOf(NetEvent.Closed.class, events.getLast());
        world.tickEnd(1, null);
        EngineFrames.In in = new EngineFrames.In(sent.getLast().body());
        in.bytes(6);
        assertEquals(0, in.u16());
        assertEquals(1, in.u16());
        assertEquals(EngineFrames.REFUSED, in.u8());
        assertEquals(9, in.u32());
        assertEquals(4, in.u8());
        assertEquals(0, in.u8(), "no WORLD section with no feed");
        assertEquals(0, in.left());
    }

    @Test
    void the_worlds_close_of_an_open_seat_is_told_after_what_it_wrote_last() {
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        world.tickEnd(1, null);
        s.write(new byte[] {0, 3, 10});
        s.close();
        world.tickEnd(2, null);
        EngineFrames.In in = new EngineFrames.In(sent.getLast().body());
        in.bytes(6);
        assertEquals(1, in.u16());
        assertEquals(5, in.u32());
        assertEquals(0, in.u8(), "out of the world once closed");
        in.bytes(6);
        assertArrayEquals(new byte[] {0, 3, 10}, in.bytes((int) in.u32()));
        assertEquals(1, in.u16());
        assertEquals(EngineFrames.CLOSED, in.u8());
        assertEquals(5, in.u32());
        assertEquals(0, in.u8());
        world.tickEnd(3, null);
        in = new EngineFrames.In(sent.getLast().body());
        in.bytes(6);
        assertEquals(0, in.u16(), "the seat gone");
    }

    @Test
    void a_lost_link_leaves_an_open_seat_silent_and_ends_one_still_logging_in() {
        HostedSeat in = open(5);
        in.write(new byte[] {(byte) 0x40});
        entry(EngineFrames.OPEN, 6, new EngineFrames.Out().str("bob").str("Token").str("").u16(0xFF));
        HostedSeat waiting = (HostedSeat) ((NetEvent.Accepted) events.get(2)).connection();
        link.lost();
        assertFalse(in.closed());
        assertTrue(waiting.closed());
        assertInstanceOf(NetEvent.Closed.class, events.getLast());
        int before = sent.size();
        in.write(new byte[] {0, 3, 10});
        world.tickEnd(1, null);
        assertEquals(before, sent.size(), "no frame to a lost link");
    }

    @Test
    void a_frame_that_breaks_the_protocol_closes_the_link_after_an_error() {
        entry(EngineFrames.OPEN, 1, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        assertEquals(EngineFrames.ERROR, sent.getLast().type());
        assertEquals("COMMANDS before HELLO", new EngineFrames.In(sent.getLast().body()).str());
        assertTrue(peerClosed);
        assertTrue(events.isEmpty());
    }

    @Test
    void a_second_open_of_a_seat_open_is_a_protocol_error() {
        open(5);
        entry(EngineFrames.OPEN, 5, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        assertEquals(EngineFrames.ERROR, sent.getLast().type());
        assertTrue(peerClosed);
    }

    /** The vectors the engine's side is held to as well (bot-lang-rs/engine's link::frames). */
    private static byte[] vector(String name) {
        try (InputStream in = EngineLinkTest.class.getResourceAsStream("engine-link-vectors.txt")) {
            for (String line : new String(in.readAllBytes(), StandardCharsets.UTF_8).split("\n")) {
                if (line.startsWith(name + "\t")) {
                    return HexFormat.of().parseHex(line.substring(name.length() + 1));
                }
            }
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        throw new AssertionError("no vector " + name);
    }

    private void feed(byte[] frame) {
        byte[] b = engine.write(frame);
        link.feed(b, 0, b.length);
    }

    private static Inbound command(NetEvent e) {
        Frame f = assertInstanceOf(NetEvent.Read.class, e).frame();
        assertTrue(f.hosted());
        return HostedDecoder.INSTANCE.decode(f, null);
    }

    @Test
    void the_engines_frames_are_the_vectors_and_read_as_their_commands() {
        feed(vector("hello"));
        assertArrayEquals(vector("welcome"), EngineFrames.frame(sent.getLast().type(), sent.getLast().body()));
        feed(vector("open"));
        HostedSeat s = (HostedSeat) ((NetEvent.Accepted) events.getFirst()).connection();
        assertEquals(7, s.id);
        assertEquals(HostedGenerator.NPCS | HostedGenerator.GROUND, s.interests());
        byte[] login = BotTransport.loginFrame(10009, "alice", "HostedTokenForAlice1", 0, new byte[0]);
        assertArrayEquals(java.util.Arrays.copyOfRange(login, 3, login.length),
                assertInstanceOf(NetEvent.Read.class, events.get(1)).frame().payload());
        s.write(new byte[] {(byte) 0x40});
        s.joined(true);
        feed(vector("commands"));
        assertEquals(5, events.size());
        assertEquals(new Inbound.Walk(Inbound.Op.WALK_TO_POINT, new Inbound.Point(122, 647),
                List.of(new Inbound.Point(3, 0), new Inbound.Point(5, -2))), command(events.get(2)));
        assertEquals(new Inbound.NoPayload(Inbound.Op.HEARTBEAT), command(events.get(3)));
        assertEquals(new Inbound.NoPayload(Inbound.Op.LOGOUT), command(events.get(4)));
        feed(vector("take"));
        assertEquals(new Inbound.TargetPosition(Inbound.Op.GROUND_ITEM_TAKE, new Inbound.Point(130, 650), 10), command(events.get(5)));
        feed(vector("interests"));
        assertEquals(HostedGenerator.NPCS, s.interests());
        feed(vector("close"));
        assertInstanceOf(NetEvent.Closed.class, events.getLast());
    }

    @Test
    void the_worlds_records_and_tick_are_the_vectors() {
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        o.send(new Outbound.WorldInfo(12, 2304, 1776, 0, 944));
        o.send(new Outbound.ServerMessage(0, 0, "Welcome to RuneScape \u00e9"));
        o.send(new Outbound.Inventory(List.of(new Outbound.Shown(10, 25, false, false), new Outbound.Shown(1277, 1, false, true))));
        o.send(new Outbound.InventoryUpdateItem(2, new Outbound.Shown(546, 3, true, false)));
        o.send(new Outbound.InventoryRemoveItem(4));
        o.send(new Outbound.Stats(new int[] {3, 10}, new int[] {5, 10}, new long[] {1000, 1154}, 7, false, 0));
        o.send(new Outbound.Stat(3, 4, 5, 1000));
        o.send(new Outbound.Experience(8, 4470));
        o.send(new Outbound.Fatigue(1500));
        o.send(new Outbound.LogoutConfirm());
        o.send(new Outbound.CantLogout());
        byte[] records = o.take();
        assertArrayEquals(vector("records"), records);
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        s.write(records);
        world.tickEnd(42, null);
        assertArrayEquals(vector("tick"), EngineFrames.frame(sent.getLast().type(), sent.getLast().body()));
    }

    private static String sha256(String ir) {
        try {
            return HexFormat.of().formatHex(java.security.MessageDigest.getInstance("SHA-256").digest(ir.getBytes(StandardCharsets.UTF_8)));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new AssertionError(e);
        }
    }

    @Test
    void a_status_is_worded_for_its_bots_owner() {
        java.util.function.Function<EngineLinks.Status, String> r = EngineLinks.Status::reason;
        assertEquals("", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_RUNNING, EngineFrames.END_NONE, 0, "")));
        assertEquals("Waiting: character in use", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED,
                EngineFrames.END_REFUSED, 4, "refused: answer 4")));
        assertEquals("Banned", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED,
                EngineFrames.END_REFUSED, 12, "refused: answer 12")));
        assertEquals("Waiting: online limit", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED,
                EngineFrames.END_REFUSED, 6, "refused: answer 6")));
        assertEquals("Waiting: world full", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED,
                EngineFrames.END_REFUSED, 14, "refused: answer 14")));
        assertEquals("Waiting: server fault", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED,
                EngineFrames.END_REFUSED, 15, "refused: answer 15")));
        assertEquals("Reconnecting", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED, EngineFrames.END_CLOSED, 3,
                "logged out: client time-out")));
        assertEquals("Waiting: world restarting", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED,
                EngineFrames.END_CLOSED, 10, "logged out: the world restarted")));
        assertEquals("Waiting: idle", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED, EngineFrames.END_CLOSED, 2,
                "logged out: idle")));
        assertEquals("Banned", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_STOPPED, EngineFrames.END_CLOSED, 6,
                "logged out: banned")));
        assertEquals("Logout refused: stays until it can log out", r.apply(new EngineLinks.Status(1, 1,
                EngineFrames.STATE_STOPPED, EngineFrames.END_DETACHED, 0, "let go of, its character held in the world")),
                "a stop whose logout the world refused, its character left standing");
        assertEquals("Script error: x is undefined", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_FAULTED,
                EngineFrames.END_NONE, 0, "tick 41: x is undefined")));
        assertEquals("Out of CPU: a loop that never ends?", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_FAULTED,
                EngineFrames.END_CLOSED, 1, "tick 9: " + EngineLinks.Status.RUNAWAY)));
        assertEquals("Waiting: engine error", r.apply(new EngineLinks.Status(1, 1, EngineFrames.STATE_FAULTED,
                EngineFrames.END_NONE, 0, "tick 3: engine error: index out of bounds")));
        assertEquals("Stuck at bot API version 0: bot.wallAt not called", r.apply(new EngineLinks.Status(1, 1,
                EngineFrames.STATE_FAULTED, EngineFrames.END_NONE, 0, "Stuck at bot API version 0: bot.wallAt not called")),
                "a fault of no tick as it was said");
    }

    private static EngineLinks.Wanted wanted(long id, String ir) {
        return new EngineLinks.Wanted(id, "u7", "alice", "Token", sha256(ir), ir, new long[] {0x11, 0x22}, "");
    }

    @Test
    void the_bots_frame_is_the_vector_each_program_sent_once_and_forgotten_when_no_bot_runs_it() {
        feed(vector("hello"));
        link.bots(3, List.of(wanted(0x77, "{\"v\":0}")), List.of(), java.util.Set.of(sha256("{\"v\":0}")));
        List<byte[]> frames = link.bots(3, List.of(wanted(0x1234, "{\"v\":1}")), List.of(0x99L), java.util.Set.of(sha256("{\"v\":1}")));
        assertEquals(1, frames.size());
        assertArrayEquals(vector("bots"), frames.getFirst());
        EngineFrames.In again = new EngineFrames.In(link.bots(3, List.of(wanted(0x1235, "{\"v\":1}")), List.of(),
                java.util.Set.of(sha256("{\"v\":1}"))).getFirst());
        again.skip(5);
        assertEquals(3, again.u16());
        assertEquals(1, again.u16(), "a program the link had goes again only in its RUN's hash");
        assertEquals(EngineFrames.RUN, again.u8());
    }

    @Test
    void the_bots_wanted_go_to_a_link_whole_at_its_welcome_and_then_as_they_change() {
        hub.want(3, List.of(wanted(0x1234, "{\"v\":1}")));
        feed(vector("hello"));
        assertEquals(2, sent.size());
        assertEquals(EngineFrames.WELCOME, sent.getFirst().type());
        assertEquals(EngineFrames.BOTS, sent.getLast().type());
        hub.want(3, List.of(wanted(0x1234, "{\"v\":1}")));
        assertEquals(2, sent.size(), "nothing changed, nothing sent");
        hub.want(3, List.of());
        EngineFrames.In in = new EngineFrames.In(sent.getLast().body());
        assertEquals(3, in.u16());
        assertEquals(2, in.u16());
        assertEquals(EngineFrames.STOP, in.u8());
        assertEquals(0x1234, in.u64());
        assertEquals(EngineFrames.FORGET, in.u8());
    }

    @Test
    void a_world_attached_or_closed_mid_link_is_told_to_the_engine_as_it_happens() {
        hub.want(4, List.of(wanted(0x1234, "{\"v\":1}")));
        feed(vector("hello"));
        assertEquals(1, sent.size(), "the WELCOME alone: world 4 is not attached yet");
        EngineWorld four = hub.attach(4, 1000, events::add, () -> ordinals++, new EngineWorld.Hooks() {
            public int clientVersion() {
                return 10009;
            }

            public byte[] limits() {
                return new byte[0];
            }

            public boolean self(Connection c, int[] out) {
                return false;
            }

            public void loadMemory(Connection c, java.util.function.Consumer<HostedMemory.Loaded> done) {}

            public void reattach(Connection c, java.util.function.Consumer<Boolean> done) {}

            public void log(String line) {}
        });
        assertEquals(3, sent.size(), "JOINED, then the world's bots wanted");
        assertArrayEquals(vector("joined"), EngineFrames.frame(sent.get(1).type(), sent.get(1).body()));
        assertEquals(EngineFrames.BOTS, sent.get(2).type());
        assertTrue(link.serves(4));
        assertEquals(List.of(link), four.links());
        byte[] open = new EngineFrames.Out().str("bob").str("Token").str("").u16(0).toByteArray();
        java.util.function.IntFunction<EngineFrames.Out> commands = join -> new EngineFrames.Out().u16(4).u32(join).u32(1)
                .u8(EngineFrames.OPEN).u32(1).u16(open.length).bytes(open, 0, open.length);
        feed(EngineFrames.COMMANDS, commands.apply(1));
        assertInstanceOf(NetEvent.Accepted.class, events.getFirst(), "the joined world takes the link's commands");
        four.close();
        assertArrayEquals(vector("left"), EngineFrames.frame(sent.getLast().type(), sent.getLast().body()));
        assertFalse(link.serves(4));
        int had = events.size();
        feed(EngineFrames.COMMANDS, commands.apply(1));
        assertEquals(had, events.size(), "commands on their way to the world that left are let go");
        assertFalse(peerClosed);
        EngineWorld left = four;
        four = hub.attach(4, 1000, events::add, () -> ordinals++, four.hooks);
        EngineFrames.Frame joined = sent.get(sent.size() - 2);
        assertEquals(EngineFrames.JOINED, joined.type(), "a world attached again joins again");
        assertArrayEquals(new EngineFrames.Out().u16(4).u32(1000).u32(2).toByteArray(), joined.body(), "as its second join");
        EngineFrames.In bots = new EngineFrames.In(sent.getLast().body());
        bots.skip(4);
        assertEquals(EngineFrames.PROGRAM, bots.u8(), "its programs sent again: the engine's world began anew");
        // The world joined again between a command's sending and its coming: the command, of the first join, lands
        // nowhere, and the world that left writes the link nothing more.
        int frames = sent.size();
        left.tickEnd(99, null);
        hub.want(4, List.of(wanted(0x1234, "{\"v\":1}"), wanted(0x5678, "{\"v\":2}")));
        assertEquals(frames + 1, sent.size(), "no TICK of the world that left; the BOTS of the one joined");
        feed(EngineFrames.COMMANDS, commands.apply(1));
        assertEquals(had, events.size(), "a command of the first join is let go, not handed to the second");
        assertFalse(peerClosed);
        feed(EngineFrames.COMMANDS, commands.apply(2));
        assertInstanceOf(NetEvent.Accepted.class, events.get(had), "the second join takes its own commands");
        four.tickEnd(100, null);
        assertEquals(EngineFrames.TICK, sent.getLast().type(), "and its ticks go");
        feed(EngineFrames.COMMANDS, commands.apply(3));
        assertTrue(peerClosed, "a join the link was never told of is a protocol error");
    }

    @Test
    void the_status_entries_are_the_vector_and_reach_the_hubs_statuses() {
        List<EngineLinks.Status> statuses = new ArrayList<>();
        hub.statuses(statuses::add);
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        feed(vector("status"));
        assertEquals(List.of(new EngineLinks.Status(3, 0x1234, EngineFrames.STATE_FAULTED, EngineFrames.END_NONE, 0, "fault: x is undefined",
                        "{\"md\":true,\"lines\":[{\"parts\":[\"\",\"\"],\"v\":[3]}]}"),
                new EngineLinks.Status(3, 0x99, EngineFrames.STATE_STOPPED, EngineFrames.END_CLOSED, 10, "its program does not load")), statuses);
    }

    /** A watcher's events, as the watch's thread hands them over. */
    private static final class Seen implements BotWatch.Viewer {
        final java.util.concurrent.BlockingQueue<String> events = new java.util.concurrent.LinkedBlockingQueue<>();

        public void event(String event, String json) {
            assertEquals("bot", event);
            events.add(json);
        }

        tools.jackson.databind.JsonNode next() throws InterruptedException {
            String json = events.poll(10, java.util.concurrent.TimeUnit.SECONDS);
            assertTrue(json != null, "a part within 10 s");
            return tools.jackson.databind.json.JsonMapper.builder().build().readTree(json);
        }
    }

    /** The controls of the TICK frame last sent, {@code kind seat code} each. */
    private List<String> lastControls() {
        EngineFrames.In in = new EngineFrames.In(sent.getLast().body());
        in.u16();
        in.u32();
        int seats = in.u16();
        for (int i = 0; i < seats; i++) {
            in.u32();
            in.u8();
            in.u16();
            in.u16();
            in.u16();
            in.skip((int) in.u32());
        }
        List<String> out = new ArrayList<>();
        for (int n = in.u16(); n > 0; n--) {
            out.add(in.u8() + " " + in.u32() + " " + in.u8());
        }
        return out;
    }

    private void entries(int seat, java.util.function.Consumer<EngineFrames.Out> each, int count) {
        EngineFrames.Out body = new EngineFrames.Out().u16(3).u32(1).u32(count);
        each.accept(body);
        feed(EngineFrames.COMMANDS, body);
    }

    @Test
    void a_watched_bot_sends_its_state_cpu_lines_and_vars_as_they_change_and_its_engine_is_told() throws Exception {
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        world.tickEnd(1, null);
        Seen seen = new Seen();
        BotWatch.Watcher w = hub.watch().watch(seen, "login", "Alice");
        world.tickEnd(2, null);
        assertTrue(lastControls().contains(EngineFrames.WATCH + " 5 1"), "the engine is told the seat is watched");
        tools.jackson.databind.JsonNode first = seen.next();
        assertEquals("alice", first.get("name").asString());
        assertTrue(first.get("full").asBoolean());
        entries(5, b -> {
            byte[] st = new EngineFrames.Out().u64(0x1234).u8(EngineFrames.STATE_RUNNING).u8(0).u8(0).str("").u16(0).toByteArray();
            b.u8(EngineFrames.STATUS).u32(5).u16(st.length).bytes(st, 0, st.length);
            byte[] cpu = new EngineFrames.Out().u8(EngineFrames.TURN_RAN).u32(9000).u32(300000).toByteArray();
            b.u8(EngineFrames.CPU).u32(5).u16(cpu.length).bytes(cpu, 0, cpu.length);
        }, 2);
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        o.send(new Outbound.Stats(new int[] {3, 10}, new int[] {5, 10}, new long[] {1000, 1154}, 7, false, 0));
        o.send(new Outbound.ServerMessage(0, 0, "You catch a shrimp"));
        s.write(o.take());
        world.tickEnd(3, null);
        tools.jackson.databind.JsonNode part = seen.next();
        assertEquals(3, part.get("tick").asInt());
        assertEquals("running", part.get("state").asString());
        assertEquals("ran", part.get("cpu").get("turn").asString());
        assertEquals(9000, part.get("cpu").get("taken").asLong());
        assertEquals(300000, part.get("cpu").get("bucket").asLong());
        assertEquals("You catch a shrimp", part.get("lines").get(0).get("text").asString());
        assertEquals("game", part.get("lines").get(0).get("kind").asString());
        world.tickEnd(4, null);
        hub.watch().askVars(w);
        world.tickEnd(5, null);
        assertTrue(lastControls().contains(EngineFrames.ASK_VARS + " 5 0"), "the variables asked of the engine");
        hub.watch().askVars(w);
        world.tickEnd(6, null);
        assertFalse(lastControls().contains(EngineFrames.ASK_VARS + " 5 0"), "asked again no sooner than a second on");
        entries(5, b -> {
            byte[] v = new EngineFrames.Out().str("{\"main.ts#n\":\"3\"}").toByteArray();
            b.u8(EngineFrames.VARS).u32(5).u16(v.length).bytes(v, 0, v.length);
        }, 1);
        world.tickEnd(7, null);
        assertEquals("3", seen.next().get("vars").get("main.ts#n").asString());
        assertTrue(seen.events.isEmpty(), "a tick with nothing new sends nothing: " + seen.events);
        byte[] hi = heard("Bob", "hi");
        entries(5, b -> b.u8(EngineFrames.HEARD).u32(5).u16(hi.length).bytes(hi, 0, hi.length), 1);
        world.tickEnd(8, null);
        tools.jackson.databind.JsonNode chat = seen.next().get("lines").get(0);
        assertEquals("public", chat.get("kind").asString());
        assertEquals("Bob", chat.get("from").asString());
        assertEquals("hi", chat.get("text").asString());
        byte[] many = heard("Ann", "x".repeat(300), "Cy", "past the bound");
        entries(5, b -> b.u8(EngineFrames.HEARD).u32(5).u16(many.length).bytes(many, 0, many.length), 1);
        Outbox messages = new Outbox();
        messages.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        for (int i = 0; i < BotWatch.LINES_A_TICK - 1; i++) {
            messages.send(new Outbound.ServerMessage(0, 0, "line " + i));
        }
        s.write(messages.take());
        world.tickEnd(9, null);
        tools.jackson.databind.JsonNode lines = seen.next().get("lines");
        assertEquals(BotWatch.LINES_A_TICK, lines.size(), "the records' lines and the chat heard within one bound");
        assertEquals("game", lines.get(BotWatch.LINES_A_TICK - 2).get("kind").asString());
        assertEquals("public", lines.get(BotWatch.LINES_A_TICK - 1).get("kind").asString());
        assertEquals(BotWatch.LINE_MOST, lines.get(BotWatch.LINES_A_TICK - 1).get("text").asString().length());
        world.tickEnd(10, null);
        assertTrue(seen.events.isEmpty(), "the chat heard goes once: " + seen.events);
        // A status of template 0, its value 3, and a log entry of tick 42 written whole: as the page reads them.
        byte[] status = {1, 1, 0, 0, 0, 0, 1, 4, 0x40, 8, 0, 0, 0, 0, 0, 0};
        byte[] entry = {0, 0, 0, 42, 0, -1, -1, -1, -1, 1, 5, 0, 2, 'h', 'i'};
        entries(5, b -> {
            byte[] n = new EngineFrames.Out().u8(EngineFrames.NOTES_STATUS | EngineFrames.NOTES_WHOLE).u16(status.length)
                    .bytes(status, 0, status.length).u8(1).u16(entry.length).bytes(entry, 0, entry.length).toByteArray();
            b.u8(EngineFrames.NOTES).u32(5).u16(n.length).bytes(n, 0, n.length);
        }, 1);
        world.tickEnd(11, null);
        tools.jackson.databind.JsonNode noted = seen.next();
        assertEquals("{\"md\":true,\"lines\":[{\"t\":0,\"v\":[3]}]}", noted.get("status").toString());
        assertTrue(noted.get("log").get("whole").asBoolean());
        assertEquals("{\"tick\":42,\"md\":false,\"line\":{\"text\":\"hi\"}}", noted.get("log").get("entries").get(0).toString());
        entries(5, b -> {
            byte[] n = new EngineFrames.Out().u8(0).u8(1).u16(entry.length).bytes(entry, 0, entry.length).toByteArray();
            b.u8(EngineFrames.NOTES).u32(5).u16(n.length).bytes(n, 0, n.length);
        }, 1);
        world.tickEnd(12, null);
        tools.jackson.databind.JsonNode added = seen.next();
        assertFalse(added.has("status"), "a status unchanged is not sent again");
        assertFalse(added.get("log").get("whole").asBoolean());
        assertEquals(1, added.get("log").get("entries").size(), "only the entry added");
        hub.watch().unwatch(w);
        world.tickEnd(13, null);
        assertTrue(lastControls().contains(EngineFrames.WATCH + " 5 0"), "the engine is told no one watches");
        byte[] none = new EngineFrames.Out().u8(0).toByteArray();
        entries(5, b -> b.u8(EngineFrames.HEARD).u32(5).u16(none.length).bytes(none, 0, none.length), 1);
        assertTrue(peerClosed, "a HEARD of no lines is a protocol error");
    }

    /** A HEARD entry's body: its lines, each a sender and its text. */
    private static byte[] heard(String... fromAndText) {
        EngineFrames.Out o = new EngineFrames.Out().u8(fromAndText.length / 2);
        for (String s : fromAndText) {
            o.str(s);
        }
        return o.toByteArray();
    }

    @Test
    void a_login_watches_at_most_its_bound_of_bots() {
        BotWatch watch = hub.watch();
        List<BotWatch.Watcher> ws = new ArrayList<>();
        for (int i = 0; i < BotWatch.PER_LOGIN; i++) {
            ws.add(watch.watch((e, j) -> {}, "login", "bot" + i));
        }
        assertTrue(ws.stream().allMatch(java.util.Objects::nonNull));
        assertNull(watch.watch((e, j) -> {}, "login", "one more"));
        assertTrue(watch.watch((e, j) -> {}, "another", "one more") != null, "another login's bound is its own");
        watch.unwatch(ws.getFirst());
        assertTrue(watch.watch((e, j) -> {}, "login", "one more") != null);
    }

    @Test
    void the_memory_entries_and_records_are_the_vectors() {
        HostedSeat s = held(7, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY);
        feed(vector("memory"));
        HostedMemory.Saved saved = s.take(HostedMemory.PERIODIC);
        assertArrayEquals(new byte[0], saved.bot().base());
        assertArrayEquals(new byte[] {1, 2, 3}, saved.bot().log());
        assertEquals(0x40, saved.bot().kept(), "what the store takes, as the engine sent it");
        assertArrayEquals(new byte[0], saved.worldMemory().base());
        assertEquals(0, saved.worldMemory().kept());
        assertNull(saved.user());
        List<byte[]> records = new ArrayList<>();
        EngineWorld.memoryRecords(records, EngineFrames.STORE_BOT, EngineFrames.PART_BASE, new byte[] {9, 8});
        EngineFrames.Out out = new EngineFrames.Out();
        out.bytes(records.getFirst(), 0, records.getFirst().length);
        EngineWorld.saveRecord(out, HostedMemory.DURABLE);
        records.clear();
        EngineWorld.memoryRecords(records, EngineFrames.STORE_END, EngineFrames.PART_BASE, new byte[0]);
        out.bytes(records.getFirst(), 0, records.getFirst().length);
        assertArrayEquals(vector("memory-records"), out.toByteArray());
    }

    @Test
    void the_memory_asks_and_answers_are_the_vectors() {
        assertArrayEquals(vector("memory-ask"), EngineFrames.memoryAsk(7, EngineFrames.EDIT, EngineFrames.STORE_WORLD, 3, 9, "u42", "",
                new byte[] {1, 2}, new byte[0], "[{\"clear\":true}]".getBytes(StandardCharsets.UTF_8)));
        byte[] f = vector("memory-answer");
        assertEquals(EngineFrames.MEMORY_ANSWER, f[4]);
        EngineFrames.MemoryAnswer a = EngineFrames.memoryAnswer(new EngineFrames.In(f, 5, f.length - 5));
        assertEquals(7, a.ask());
        assertEquals(EngineFrames.MEMORY_DONE, a.outcome());
        assertEquals(0x1122334455667788L, a.version());
        assertEquals(100, a.kept());
        assertEquals(65536, a.cap());
        assertEquals("", a.why());
        assertEquals("{\"t\":\"obj\",\"id\":1,\"items\":[]}", new String(a.tree(), StandardCharsets.UTF_8));
        assertEquals(EngineFrames.MEMORY_LIVE, a.part());
        assertArrayEquals(new byte[] {0}, a.bytes());
    }

    /** Seat {@code seat} opened, its login answered, and its bot's memory read as {@code bot} and its user's as {@code mine}. */
    private HostedSeat held(int seat, HostedMemory.Kept bot, HostedMemory.Kept mine) {
        feed(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL));
        entry(EngineFrames.OPEN, seat, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        HostedSeat s = (HostedSeat) ((NetEvent.Accepted) events.get(events.size() - 2)).connection();
        s.write(new byte[] {(byte) 0x40});
        s.joined(true);
        world.tickEnd(1, null);
        reads.getLast().accept(new HostedMemory.Loaded(4, bot, mine, HostedMemory.User.NONE));
        return s;
    }

    /** The records of seat {@code seat} in the last frame, each its kind and its fields; none where it has none. */
    private List<byte[]> records(int seat) {
        EngineFrames.In in = new EngineFrames.In(sent.getLast().body());
        in.bytes(6);
        int n = in.u16();
        for (int k = 0; k < n; k++) {
            int id = (int) in.u32();
            in.bytes(7);
            byte[] records = in.bytes((int) in.u32());
            if (id == seat) {
                List<byte[]> out = new ArrayList<>();
                EngineFrames.In r = new EngineFrames.In(records);
                while (r.left() > 0) {
                    out.add(r.bytes(r.u16() - 2));
                }
                return out;
            }
        }
        return List.of();
    }

    /** The MEMORY records of {@code records}: store, part, last, and the bytes' length. */
    private static List<String> memory(List<byte[]> records) {
        List<String> out = new ArrayList<>();
        for (byte[] r : records) {
            if ((r[0] & 0xFF) == HostedGenerator.MEMORY) {
                out.add(r[1] + " " + r[2] + " " + r[3] + " " + (r.length - 4));
            }
        }
        return out;
    }

    @Test
    void a_seats_memory_is_read_once_its_player_is_in_the_world_and_sent_in_chunks_its_end_last() {
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        world.tickEnd(1, null);
        assertEquals(1, reads.size(), "read once its player is in the world");
        world.tickEnd(2, null);
        assertEquals(1, reads.size(), "once");
        reads.getFirst().accept(new HostedMemory.Loaded(4, new HostedMemory.Kept(new byte[70_000], new byte[] {1, 2}, 900),
                new HostedMemory.Kept(new byte[] {3}, new byte[0], 0), new HostedMemory.User(9, new byte[] {7}, 1)));
        world.tickEnd(3, null);
        assertEquals(List.of("0 0 0 60000", "0 0 1 10000", "0 1 1 2", "1 0 1 1", "1 1 1 0", "2 0 1 9", "3 0 1 0"), memory(records(5)));
        world.tickEnd(4, null);
        assertEquals(List.of(), memory(records(5)));
    }

    @Test
    void a_read_that_failed_is_asked_again_later() {
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        world.tickEnd(1, null);
        reads.getFirst().accept(null);
        for (int t = 2; t < 1 + EngineWorld.MEMORY_AGAIN; t++) {
            world.tickEnd(t, null);
        }
        assertEquals(1, reads.size());
        world.tickEnd(1 + EngineWorld.MEMORY_AGAIN, null);
        assertEquals(2, reads.size());
    }

    @Test
    void a_save_takes_what_changed_since_the_last_stored_and_tells_the_engine() {
        HostedSeat s = held(7, new HostedMemory.Kept(new byte[] {5}, new byte[0], 5), HostedMemory.Kept.EMPTY);
        assertNull(s.take(HostedMemory.PERIODIC), "nothing changed since it was read");
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_LOG).u8(0).u64(10).u8(1));
        assertNull(s.take(HostedMemory.PERIODIC), "a part stands once its last chunk came");
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_LOG).u8(1).u64(20).u8(2));
        assertNull(s.take(HostedMemory.DURABLE), "a durable save writes the character alone");
        HostedMemory.Saved first = s.take(HostedMemory.PERIODIC);
        assertArrayEquals(new byte[] {5}, first.bot().base());
        assertArrayEquals(new byte[] {1, 2}, first.bot().log());
        assertEquals(20, first.bot().kept(), "what it takes as its last chunk said");
        assertNull(first.worldMemory());
        HostedMemory.Saved again = s.take(HostedMemory.PERIODIC);
        assertArrayEquals(new byte[] {1, 2}, again.bot().log(), "not stored yet: taken again");
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_BASE).u8(1).u64(60).u8(6));
        s.stored(first);
        HostedMemory.Saved base = s.take(HostedMemory.PERIODIC);
        assertArrayEquals(new byte[] {6}, base.bot().base(), "a change since the save stored: still to write");
        assertEquals(60, base.bot().kept());
        assertArrayEquals(new byte[0], base.bot().log(), "a base empties the log");
        s.stored(base);
        assertNull(s.take(HostedMemory.FINAL));
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_USER).u8(EngineFrames.PART_BASE).u8(1).u64(13).u64(3).u8(9));
        HostedMemory.User user = s.take(HostedMemory.PERIODIC).user();
        assertEquals(3, user.version());
        assertEquals(13, user.kept());
        world.tickEnd(2, null);
        List<String> saves = new ArrayList<>();
        for (byte[] r : records(7)) {
            if ((r[0] & 0xFF) == HostedGenerator.SAVE) {
                saves.add(Integer.toString(r[1]));
            }
        }
        assertEquals(List.of("1", "1", "2", "1", "1", "1", "3", "1"), saves, "each save told, of its kind");
    }

    @Test
    void a_users_next_bot_gets_the_memory_their_last_sent_on_any_world_while_its_save_is_held_back() {
        HostedSeat first = held(7, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY);
        EngineWorld four = hub.attach(4, 640, events::add, () -> ordinals++, world.hooks);
        inWorld(4, 5);
        four.tickEnd(1, null);
        reads.getLast().accept(new HostedMemory.Loaded(4, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, HostedMemory.User.NONE));
        four.tickEnd(2, null);
        assertArrayEquals(new byte[0], userMemory(records(5)), "none yet");

        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_USER).u8(EngineFrames.PART_BASE).u8(1).u64(13).u64(3).u8(9));
        HostedMemory.Saved last = first.take(HostedMemory.FINAL);
        assertEquals(3, last.user().version());
        entry(EngineFrames.CLOSE, 7, new EngineFrames.Out());
        // The final save held back, never stored: the read of the next bot's memory finds what was kept before it.
        HostedSeat next = inWorld(4, 7);
        four.tickEnd(3, null);
        reads.getLast().accept(new HostedMemory.Loaded(4, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY,
                new HostedMemory.User(2, new byte[] {1, 1}, 2)));
        four.tickEnd(4, null);
        assertArrayEquals(new EngineFrames.Out().u64(3).u8(9).toByteArray(), userMemory(records(7)),
                "the memory the last bot sent, on another world, over the older one read and the one this world had");
        HostedMemory.Saved fours = next.take(HostedMemory.PERIODIC);
        assertEquals(3, fours.user().version(), "and not stored yet, so this world's saves write it too");
        first.stored(last);
        assertNull(next.take(HostedMemory.PERIODIC), "stored by the first world's save");
    }

    @Test
    void a_users_memory_is_freed_once_no_seat_of_theirs_stands_and_their_last_save_is_stored() {
        HostedSeat first = held(7, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY);
        assertEquals(1, hub.users().size());
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_USER).u8(EngineFrames.PART_BASE).u8(1).u64(13).u64(3).u8(9));
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_WORLD).u8(EngineFrames.PART_BASE).u8(1).u64(70).u8(6));
        HostedMemory.Saved last = first.take(HostedMemory.FINAL);
        entry(EngineFrames.CLOSE, 7, new EngineFrames.Out());
        world.tickEnd(2, null);
        assertEquals(1, hub.users().size(), "no seat of theirs stands, but their last save is not stored");
        // The next bot starts before it is: its read, asked now, may run before the save commits.
        inWorld(3, 5);
        world.tickEnd(3, null);
        first.stored(last);
        assertEquals(1, hub.users().size(), "held while a read asked before their last save was stored is out");
        reads.getLast().accept(new HostedMemory.Loaded(4, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY,
                new HostedMemory.User(2, new byte[] {1, 1}, 2)));
        world.tickEnd(4, null);
        List<byte[]> records = records(5);
        assertArrayEquals(new EngineFrames.Out().u64(3).u8(9).toByteArray(), userMemory(records), "the read found them held");
        assertEquals(List.of("0 0 1 0", "0 1 1 0", "1 0 1 1", "1 1 1 0", "2 0 1 9", "3 0 1 0"), memory(records), "their world store too");
        entry(EngineFrames.CLOSE, 5, new EngineFrames.Out());
        world.tickEnd(5, null);
        assertEquals(0, hub.users().size(), "freed with their last seat, all of it written");
    }

    @Test
    void many_users_cycling_on_two_worlds_leave_the_hub_holding_none() {
        EngineWorld four = hub.attach(4, 640, events::add, () -> ordinals++, world.hooks);
        feed(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL));
        List<Runnable> stores = new ArrayList<>();
        int tick = 1;
        for (int round = 0; round < 60; round++) {
            int number = round % 2 == 0 ? 3 : 4;
            EngineWorld on = number == 3 ? world : four;
            int seat = round % 3 == 0 ? 7 : 5;
            HostedSeat s = inWorld(number, seat);
            on.tickEnd(tick++, null);
            reads.getLast().accept(new HostedMemory.Loaded(100 + round % 7, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY,
                    HostedMemory.User.NONE));
            entryOn(number, EngineFrames.MEMORY, seat, new EngineFrames.Out().u8(EngineFrames.STORE_USER).u8(EngineFrames.PART_BASE)
                    .u8(1).u64(1).u64(round + 1).u8(round));
            entryOn(number, EngineFrames.MEMORY, seat, new EngineFrames.Out().u8(EngineFrames.STORE_WORLD).u8(EngineFrames.PART_LOG)
                    .u8(1).u64(1).u8(round));
            HostedMemory.Saved saved = s.take(HostedMemory.FINAL);
            entryOn(number, EngineFrames.CLOSE, seat, new EngineFrames.Out());
            on.tickEnd(tick++, null);
            // Some saves stored at once, the rest only after later users came and went.
            if (round % 4 == 0) {
                stores.add(() -> s.stored(saved));
            } else {
                s.stored(saved);
            }
        }
        assertTrue(hub.users().size() > 0, "those whose last save is not stored are held");
        stores.forEach(Runnable::run);
        assertEquals(0, hub.users().size());
    }

    /** Seat {@code seat} of world {@code number} opened and its player in the world; the link welcomed before. */
    private HostedSeat inWorld(int number, int seat) {
        entryOn(number, EngineFrames.OPEN, seat, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        HostedSeat s = null;
        for (NetEvent e : events) {
            if (e instanceof NetEvent.Accepted a && a.connection() instanceof HostedSeat h && h.id == seat) {
                s = h;
            }
        }
        s.write(new byte[] {(byte) 0x40});
        s.joined(true);
        return s;
    }

    private void entryOn(int number, int kind, int seat, EngineFrames.Out body) {
        byte[] b = body.toByteArray();
        feed(EngineFrames.COMMANDS, new EngineFrames.Out().u16(number).u32(1).u32(1).u8(kind).u32(seat).u16(b.length).bytes(b, 0, b.length));
    }

    /** The bytes of the user's memory the STORE_USER records of {@code records} carry. */
    private static byte[] userMemory(List<byte[]> records) {
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        for (byte[] r : records) {
            if ((r[0] & 0xFF) == HostedGenerator.MEMORY && r[1] == EngineFrames.STORE_USER) {
                out.write(r, 4, r.length - 4);
            }
        }
        return out.toByteArray();
    }

    @Test
    void a_reattach_sends_the_memory_held_again() {
        HostedSeat s = held(7, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY);
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_BASE).u8(1).u64(8).u8(4).u8(4));
        world.tickEnd(2, null);
        entry(EngineFrames.DETACH, 7, new EngineFrames.Out());
        entry(EngineFrames.OPEN, 8, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        assertEquals(8, s.id, "taken up");
        world.tickEnd(3, null);
        assertEquals(List.of("0 0 1 2", "0 1 1 0", "1 0 1 0", "1 1 1 0", "2 0 1 0", "3 0 1 0"), memory(records(8)));
    }

    @Test
    void memory_before_the_world_sent_its_own_breaks_the_protocol() {
        HostedSeat s = open(5);
        s.write(new byte[] {(byte) 0x40});
        entry(EngineFrames.MEMORY, 5, new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_LOG).u8(1).u64(1).u8(1));
        assertEquals(EngineFrames.ERROR, sent.getLast().type());
        assertTrue(peerClosed);
    }

    @Test
    void the_error_is_the_vector() {
        entry(EngineFrames.OPEN, 1, new EngineFrames.Out().str("alice").str("Token").str("").u16(0xFF));
        assertArrayEquals(vector("error"), EngineFrames.frame(sent.getLast().type(), sent.getLast().body()));
    }
}
