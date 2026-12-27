package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.HostedMemory;
import fastrsc.server.persist.NewCharacter;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;
import tools.jackson.databind.node.ObjectNode;

/**
 * The website's asks of kept memory (docs/hosted-engine.md §10.1) over a world with no game behind it and an engine the
 * test plays: each taken to whoever owns the store, a seat's fleet, a let-go seat's copy or the rows, which are written
 * by compare-and-write and made again on a race; a store passing between owners waited for; and a bot's load during a
 * row's edit read again. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedMemoryEditTest {

    private static final long USER = 4;
    private final JsonMapper mapper = JsonMapper.builder().build();
    private final List<NetEvent> events = new ArrayList<>();
    private final List<java.util.function.Consumer<HostedMemory.Loaded>> reads = new ArrayList<>();
    private final List<EngineFrames.Frame> sent = new ArrayList<>();
    private final EngineLinks hub = new EngineLinks(line -> {});
    private final EngineWorld world = hub.attach(3, 640, events::add, new java.util.function.IntSupplier() {
        int next = 7;

        public int getAsInt() {
            return next++;
        }
    }, new EngineWorld.Hooks() {
        public int clientVersion() {
            return 10009;
        }

        public byte[] limits() {
            return new byte[0];
        }

        public boolean self(Connection c, int[] out) {
            out[0] = 12;
            out[1] = 130;
            out[2] = 650;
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
    private final HostedWire.EngineEnd engine = new HostedWire.EngineEnd();
    private final EngineLink link = hub.open(HostedWire.Trusted.grant(), new EngineLink.Peer() {
        public void write(byte[] bytes) {
            engine.feed(bytes, 0, bytes.length, sent::add);
        }

        public void close() {}
    }, -1, -1);

    /** The rows as the test keeps them, and the replaces asked of them. */
    private HostedMemory.Loaded rowsNow = new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY,
            new HostedMemory.Kept(new byte[] {1}, new byte[] {2}, 3), new HostedMemory.User(5, new byte[] {9}, 1));
    private boolean replaceWrites = true;
    private final List<Object[]> replaced = new ArrayList<>();
    private final Rows rows = new Rows();
    private final MapLinks.Memory memory = hub.memory(rows);
    private final List<JsonNode> answers = new ArrayList<>();

    private final class Rows implements CharacterStore {
        public CompletableFuture<HostedMemory.Loaded> hostedMemoryRows(long userId, long characterId, String character, int world) {
            return CompletableFuture.completedFuture(rowsNow);
        }

        public CompletableFuture<Boolean> hostedMemoryReplace(long userId, long characterId, String character, int world,
                HostedMemory.Loaded was, HostedMemory.Kept kept, HostedMemory.User user) {
            replaced.add(new Object[] {characterId, world, was, kept, user});
            return CompletableFuture.completedFuture(replaceWrites);
        }

        public CompletableFuture<Optional<CharacterRow>> load(String username) {
            throw new UnsupportedOperationException();
        }

        public CompletableFuture<CharacterRow> create(NewCharacter c) {
            throw new UnsupportedOperationException();
        }

        public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            throw new UnsupportedOperationException();
        }

        public CompletableFuture<List<String>> usernames() {
            throw new UnsupportedOperationException();
        }

        public CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            throw new UnsupportedOperationException();
        }

        public CompletableFuture<Void> save(CharacterRow row) {
            throw new UnsupportedOperationException();
        }

        public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            throw new UnsupportedOperationException();
        }

        public void close() {}
    }

    private void feed(int type, EngineFrames.Out body) {
        byte[] f = engine.write(EngineFrames.frame(type, body.toByteArray()));
        link.feed(f, 0, f.length);
    }

    private void entry(int kind, int seat, EngineFrames.Out body) {
        byte[] b = body.toByteArray();
        feed(EngineFrames.COMMANDS, new EngineFrames.Out().u16(3).u32(1).u32(1).u8(kind).u32(seat).u16(b.length).bytes(b, 0, b.length));
    }

    private void hello() {
        feed(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL));
    }

    /** Seat {@code seat}, character {@code name}, opened and in the world, its memory read and not yet back. */
    private HostedSeat seat(int seat, String name, int tick) {
        entry(EngineFrames.OPEN, seat, new EngineFrames.Out().str(name).str("Token").str("").u16(0xFF));
        HostedSeat s = null;
        for (NetEvent e : events) {
            if (e instanceof NetEvent.Accepted a && ((HostedSeat) a.connection()).id == seat) {
                s = (HostedSeat) a.connection();
            }
        }
        s.write(new byte[] {(byte) 0x40});
        s.joined(true);
        world.tickEnd(tick, null);
        return s;
    }

    private ObjectNode ask(String store) {
        ObjectNode m = mapper.createObjectNode();
        m.put("op", "memory").put("id", 11).put("user", USER).put("store", store);
        switch (store) {
            case "world" -> m.put("world", 3);
            case "bot" -> m.put("characterId", 77).put("character", "alice");
            default -> {}
        }
        return m;
    }

    private ObjectNode edit(String store) {
        ObjectNode m = ask(store);
        m.putArray("edits").addObject().put("clear", true);
        return m;
    }

    private void send(ObjectNode msg) {
        memory.ask(msg, json -> {
            synchronized (answers) {
                answers.add(mapper.readTree(json));
            }
        });
    }

    private JsonNode lastAnswer() {
        synchronized (answers) {
            return answers.getLast();
        }
    }

    private int asked() {
        synchronized (sent) {
            return (int) sent.stream().filter(f -> f.type() == EngineFrames.MEMORY_ASK).count();
        }
    }

    /** Waits, up to past the asks' own wait, for {@code done}. */
    private static void await(java.util.function.BooleanSupplier done) {
        long by = System.nanoTime() + 2 * HostedMemoryAsks.WAIT_MS * 1_000_000;
        while (!done.getAsBoolean()) {
            assertTrue(System.nanoTime() < by, "waited past the asks' own wait");
            try {
                Thread.sleep(5);
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        }
    }

    /** The last MEMORY ask the engine was sent: ask, op, store, world, seat, user, character, base, log, edits. */
    private Object[] lastAsk() {
        EngineFrames.Frame f;
        synchronized (sent) {
            f = sent.getLast();
        }
        assertEquals(EngineFrames.MEMORY_ASK, f.type());
        EngineFrames.In in = new EngineFrames.In(f.body());
        return new Object[] {(int) in.u32(), in.u8(), in.u8(), in.u16(), (int) in.u32(), in.str(), in.str(), in.bytes((int) in.u32()),
                in.bytes((int) in.u32()), new String(in.bytes((int) in.u32()), StandardCharsets.UTF_8)};
    }

    private void answer(int ask, int outcome, long version, int part, byte[] bytes) {
        byte[] tree = "{\"t\":\"obj\",\"id\":1,\"items\":[]}".getBytes(StandardCharsets.UTF_8);
        feed(EngineFrames.MEMORY_ANSWER, new EngineFrames.Out().u32(ask).u8(outcome).u64(version).u32(10).u32(65536).str("")
                .u32(tree.length).bytes(tree, 0, tree.length).u8(part).u32(bytes.length).bytes(bytes, 0, bytes.length));
    }

    private void answer(int ask, int outcome, long version, byte[] bytes) {
        answer(ask, outcome, version, EngineFrames.PART_BASE, bytes);
    }

    @Test
    void a_store_a_seat_holds_is_asked_of_its_fleet_and_answered_live() {
        hello();
        seat(7, "alice", 1);
        reads.getLast().accept(new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, HostedMemory.User.NONE));
        send(edit("bot"));
        Object[] a = lastAsk();
        assertEquals(EngineFrames.EDIT, a[1]);
        assertEquals(EngineFrames.STORE_BOT, a[2]);
        assertEquals(3, a[3]);
        assertEquals(7, a[4], "the seat's");
        assertEquals("u4", a[5]);
        assertEquals(0, ((byte[]) a[7]).length, "its fleet holds the store");
        assertEquals("[{\"clear\":true}]", a[9]);
        answer((int) a[0], EngineFrames.MEMORY_DONE, 0x1234L, new byte[0]);
        JsonNode got = lastAnswer();
        assertEquals(11, got.path("id").asInt());
        assertEquals("done", got.path("outcome").asString());
        assertEquals("0000000000001234", got.path("version").asString());
        assertTrue(got.path("live").asBoolean());
        assertEquals("obj", got.path("tree").path("t").asString());
        assertTrue(replaced.isEmpty(), "the fleet's store is the engine's to save");
        send(edit("user"));
        assertEquals(7, lastAsk()[4], "the user's memory too, held with the seat");
    }

    @Test
    void a_fleet_that_let_go_of_the_store_since_has_it_asked_of_where_it_is_now() {
        hello();
        seat(7, "alice", 1);
        reads.getLast().accept(new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, HostedMemory.User.NONE));
        send(edit("world"));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_NOT_HELD, 0, new byte[0]);
        await(() -> asked() == 2);
        assertEquals(7, lastAsk()[4], "its seat's fleet, asked again");
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 2, new byte[0]);
        assertEquals("done", lastAnswer().path("outcome").asString());
    }

    @Test
    void a_bot_whose_seat_is_yet_to_hold_its_memory_is_waited_for_and_then_asked_of_its_fleet() {
        hello();
        seat(7, "alice", 1);
        send(edit("bot"));
        assertEquals(0, asked(), "not yet");
        reads.getLast().accept(new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, HostedMemory.User.NONE));
        await(() -> asked() == 1);
        assertEquals(7, lastAsk()[4], "the seat's fleet, once it holds the store");
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 2, new byte[0]);
        assertEquals("done", lastAnswer().path("outcome").asString());
    }

    @Test
    void a_store_that_does_not_settle_within_its_while_is_unavailable() {
        hello();
        seat(7, "alice", 1);
        send(edit("bot"));
        long at = System.nanoTime();
        await(() -> !answers.isEmpty());
        assertEquals("unavailable", lastAnswer().path("outcome").asString());
        assertTrue(System.nanoTime() - at >= (HostedMemoryAsks.SETTLE_MS - 100) * 1_000_000, "after its while");
        assertEquals(0, asked());
    }

    @Test
    void a_store_a_let_go_seat_holds_is_edited_in_its_copy_which_its_next_save_writes() {
        hello();
        HostedSeat s = seat(7, "alice", 1);
        reads.getLast().accept(new HostedMemory.Loaded(USER, new HostedMemory.Kept(new byte[] {3}, new byte[] {4}, 2),
                new HostedMemory.Kept(new byte[] {1}, new byte[0], 1), new HostedMemory.User(5, new byte[] {9}, 1)));
        entry(EngineFrames.DETACH, 7, new EngineFrames.Out());
        assertEquals(HostedSeat.State.DETACHED, s.state);
        send(edit("bot"));
        Object[] a = lastAsk();
        assertEquals(0, a[4], "no seat: the copy, sent");
        assertArrayEquals(new byte[] {3}, (byte[]) a[7]);
        assertArrayEquals(new byte[] {4}, (byte[]) a[8]);
        answer((int) a[0], EngineFrames.MEMORY_DONE, 6, EngineFrames.PART_LOG, new byte[] {5, 5});
        assertEquals("done", lastAnswer().path("outcome").asString());
        assertEquals(false, lastAnswer().path("live").asBoolean());
        send(edit("world"));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 7, EngineFrames.PART_BASE, new byte[] {8});
        send(edit("user"));
        a = lastAsk();
        assertArrayEquals(new byte[] {0, 0, 0, 0, 0, 0, 0, 5, 9}, (byte[]) a[7], "the user's held, its version first");
        answer((int) a[0], EngineFrames.MEMORY_DONE, 8, EngineFrames.PART_BASE, new byte[] {0, 0, 0, 0, 0, 0, 0, 6, 2});
        assertTrue(replaced.isEmpty(), "no row written");
        HostedMemory.Saved saved = world.take(s, HostedMemory.PERIODIC);
        assertArrayEquals(new byte[] {3}, saved.bot().base());
        assertArrayEquals(new byte[] {4, 5, 5}, saved.bot().log(), "the edit as its log's next part");
        assertEquals(10, saved.bot().kept(), "what the engine's answer says it takes");
        assertArrayEquals(new byte[] {8}, saved.worldMemory().base());
        assertEquals(10, saved.worldMemory().kept());
        assertEquals(6, saved.user().version());
        assertArrayEquals(new byte[] {2}, saved.user().bytes());
        assertEquals(10, saved.user().kept());
    }

    @Test
    void a_bot_that_logged_out_with_its_memory_unsaved_has_its_edit_wait_for_the_save_then_made_on_the_row() {
        hello();
        HostedSeat s = seat(7, "alice", 1);
        reads.getLast().accept(new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, HostedMemory.User.NONE));
        entry(EngineFrames.MEMORY, 7, new EngineFrames.Out().u8(EngineFrames.STORE_BOT).u8(EngineFrames.PART_BASE).u8(1).u64(8).u8(4).u8(4));
        world.tickEnd(2, null);
        world.closed(s);
        send(edit("bot"));
        assertEquals(0, asked(), "its final save is yet to be taken");
        HostedMemory.Saved last = world.take(s, HostedMemory.FINAL);
        assertArrayEquals(new byte[] {4, 4}, last.bot().base());
        assertEquals(8, last.bot().kept());
        assertEquals(0, asked(), "nor stored");
        world.stored(last);
        await(() -> asked() == 1);
        assertEquals(0, lastAsk()[4], "the row's, once its save is stored");
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 3, EngineFrames.PART_LOG, new byte[] {6});
        assertEquals("done", lastAnswer().path("outcome").asString());
        assertEquals(1, replaced.size());
    }

    @Test
    void a_store_none_holds_is_read_from_its_rows_and_shown_by_the_engine_with_no_seat() {
        hello();
        send(ask("user"));
        Object[] a = lastAsk();
        assertEquals(EngineFrames.SHOW, a[1]);
        assertEquals(0, a[4], "no seat");
        assertArrayEquals(new byte[] {0, 0, 0, 0, 0, 0, 0, 5, 9}, (byte[]) a[7], "the row, its version first");
        answer((int) a[0], EngineFrames.MEMORY_DONE, 0x77L, new byte[0]);
        assertEquals("done", lastAnswer().path("outcome").asString());
        assertEquals(false, lastAnswer().path("live").asBoolean());
        send(ask("world"));
        a = lastAsk();
        assertArrayEquals(new byte[] {1}, (byte[]) a[7]);
        assertArrayEquals(new byte[] {2}, (byte[]) a[8]);
    }

    @Test
    void a_rows_edit_is_appended_by_compare_and_write_and_made_again_where_it_changed_since() {
        hello();
        send(edit("world"));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 4, EngineFrames.PART_LOG, new byte[] {8, 8});
        assertEquals("done", lastAnswer().path("outcome").asString());
        Object[] r = replaced.getLast();
        assertEquals(3, r[1]);
        assertTrue(r[2] == rowsNow, "over what was read");
        assertArrayEquals(new byte[] {1}, ((HostedMemory.Kept) r[3]).base());
        assertArrayEquals(new byte[] {2, 8, 8}, ((HostedMemory.Kept) r[3]).log(), "appended to its log");
        assertEquals(10, ((HostedMemory.Kept) r[3]).kept(), "what the engine's answer says it takes");
        send(edit("world"));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 4, EngineFrames.PART_BASE, new byte[] {7});
        assertArrayEquals(new byte[] {7}, ((HostedMemory.Kept) replaced.getLast()[3]).base(), "a new base");
        assertEquals(0, ((HostedMemory.Kept) replaced.getLast()[3]).log().length);
        send(edit("user"));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 4, new byte[] {0, 0, 0, 0, 0, 0, 0, 6, 1});
        HostedMemory.User u = (HostedMemory.User) replaced.getLast()[4];
        assertEquals(6, u.version());
        assertArrayEquals(new byte[] {1}, u.bytes());
        assertEquals(10, u.kept());
        // A race: the row changed between its read and the write. Read again and made again on it, never refused.
        replaceWrites = false;
        int before = asked();
        send(edit("bot"));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 4, EngineFrames.PART_LOG, new byte[] {1});
        await(() -> asked() == before + 2);
        replaceWrites = true;
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 5, EngineFrames.PART_LOG, new byte[] {1});
        assertEquals("done", lastAnswer().path("outcome").asString());
        assertEquals(List.of("done", "done", "done", "done"), answers.stream().map(j -> j.path("outcome").asString()).toList(),
                "one answer an edit, none stale");
    }

    @Test
    void a_users_memory_the_engine_changed_where_it_holds_it_is_written_over_an_earlier_version_alone() {
        hello();
        send(edit("user"));
        replaceWrites = false;
        rowsNow = new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, new HostedMemory.User(9, new byte[] {3}, 1));
        answer((int) lastAsk()[0], EngineFrames.MEMORY_DONE, 4, EngineFrames.MEMORY_LIVE, new byte[] {0, 0, 0, 0, 0, 0, 0, 8, 1});
        assertEquals("done", lastAnswer().path("outcome").asString(), "the row stored past it since: done");
        assertEquals(1, replaced.size(), "not made again");
        assertEquals(1, asked());
    }

    @Test
    void the_engines_refusal_of_an_edit_past_a_limit_is_passed_on_and_nothing_written() {
        hello();
        send(edit("user"));
        int n = (int) lastAsk()[0];
        byte[] tree = new byte[0];
        feed(EngineFrames.MEMORY_ANSWER, new EngineFrames.Out().u32(n).u8(EngineFrames.MEMORY_REFUSED).u64(3).u32(70_000).u32(65536)
                .str("past MAX_SHARED").u32(0).bytes(tree, 0, 0).u8(EngineFrames.PART_BASE).u32(0));
        assertEquals("refused", lastAnswer().path("outcome").asString());
        assertEquals("past MAX_SHARED", lastAnswer().path("why").asString());
        assertTrue(replaced.isEmpty());
    }

    @Test
    void an_ask_past_the_edits_limits_is_refused_before_the_engine_and_one_past_the_asks_waiting_unavailable() {
        hello();
        ObjectNode many = ask("user");
        var list = many.putArray("edits");
        for (int i = 0; i <= HostedMemoryAsks.EDITS_MOST; i++) {
            list.addObject().put("clear", true);
        }
        send(many);
        assertEquals("refused", lastAnswer().path("outcome").asString());
        ObjectNode big = ask("user");
        big.putArray("edits").addObject().putObject("set").put("t", "text").put("v", "x".repeat(HostedMemoryAsks.EDIT_BYTES));
        send(big);
        assertEquals("refused", lastAnswer().path("outcome").asString());
        assertEquals(0, asked());
        for (int i = 0; i < HostedMemoryAsks.MOST; i++) {
            send(ask("user"));
        }
        int before = answers.size();
        send(ask("user"));
        assertEquals(before + 1, answers.size());
        assertEquals("unavailable", lastAnswer().path("outcome").asString());
    }

    @Test
    void a_bots_load_that_comes_back_while_its_users_rows_are_edited_is_read_again() {
        hello();
        send(edit("user"));
        int n = (int) lastAsk()[0];
        HostedSeat s = seat(7, "alice", 1);
        reads.getLast().accept(new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, new HostedMemory.User(5,
                new byte[] {9}, 1)));
        assertNotEquals(HostedSeat.Memory.HELD, s.memory, "read before the edit was written");
        answer(n, EngineFrames.MEMORY_DONE, 4, new byte[] {0, 0, 0, 0, 0, 0, 0, 6, 1});
        assertEquals("done", lastAnswer().path("outcome").asString());
        for (int t = 2; t <= 1 + EngineWorld.MEMORY_AGAIN; t++) {
            world.tickEnd(t, null);
        }
        assertEquals(2, reads.size(), "read again");
        reads.getLast().accept(new HostedMemory.Loaded(USER, HostedMemory.Kept.EMPTY, HostedMemory.Kept.EMPTY, new HostedMemory.User(6,
                new byte[] {1}, 1)));
        assertEquals(HostedSeat.Memory.HELD, s.memory, "a read asked after the edit stands");
    }
}
