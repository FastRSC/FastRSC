package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.Mob;
import fastrsc.server.net.EngineFrames;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.HexFormat;
import org.junit.jupiter.api.Test;

/**
 * The hosted engine's WORLD sections ({@link EngineWire}) of samples made by hand: a snapshot, then deltas carrying only
 * what changed, then a snapshot of where they left the world, which the engine's mirror is held to (the vectors'
 * {@code world-*}, bot-lang-rs/engine's link::world). A deliberate deviation (design §2, D-hosted-engine).
 */
class EngineWireTest {

    private static final long ALICE = 0x0123_4567_89AB_CDEFL;
    private static final long BOB = 202;
    private static final long CAROL = 303;

    private static int player(FeedTick t, int index, String name, long hash, int x, int y, int sprite, int bits, long move) {
        int o = t.addPlayer();
        int[] r = t.player;
        r[o + FeedTick.P_INDEX] = index;
        r[o + FeedTick.P_X] = x;
        r[o + FeedTick.P_Y] = y;
        r[o + FeedTick.P_SPRITE] = sprite;
        r[o + FeedTick.P_HITS] = 10;
        r[o + FeedTick.P_MAX_HITS] = 12;
        r[o + FeedTick.P_COMBAT] = 3;
        r[o + FeedTick.P_BITS] = bits;
        r[o + FeedTick.P_GROUP] = 10;
        r[o + FeedTick.P_DAMAGE] = Mob.NO_DAMAGE;
        r[o + FeedTick.P_BUBBLE] = -1;
        int refs = (o / FeedTick.PLAYER) * FeedTick.PLAYER_REFS;
        t.playerRefs[refs] = name;
        int l = (o / FeedTick.PLAYER) * FeedTick.PLAYER_LONGS;
        t.playerLong[l + FeedTick.PL_HASH] = hash;
        t.playerLong[l + FeedTick.PL_MOVE] = move;
        r[o + FeedTick.P_LINE_TO] = -1;
        return o;
    }

    /** Player {@code o}'s line of the tick: its {@code FeedTick.LINE} bits, its recipient's index, its text. */
    private static void says(FeedTick t, int o, int bits, int to, String text) {
        t.player[o + FeedTick.P_LINE] = FeedTick.LINE | bits;
        t.player[o + FeedTick.P_LINE_TO] = to;
        t.playerRefs[(o / FeedTick.PLAYER) * FeedTick.PLAYER_REFS + 2] = text;
    }

    private static int npc(FeedTick t, int index, int id, int x, int y, int sprite, int bits, long move) {
        int o = t.addNpc();
        int[] r = t.npc;
        r[o + FeedTick.N_INDEX] = index;
        r[o + FeedTick.N_ID] = id;
        r[o + FeedTick.N_X] = x;
        r[o + FeedTick.N_Y] = y;
        r[o + FeedTick.N_SPRITE] = sprite;
        r[o + FeedTick.N_HITS] = 5;
        r[o + FeedTick.N_MAX_HITS] = 5;
        r[o + FeedTick.N_BITS] = bits;
        r[o + FeedTick.N_DAMAGE] = Mob.NO_DAMAGE;
        t.npcLong[(o / FeedTick.NPC) * FeedTick.NPC_LONGS] = move;
        r[o + FeedTick.N_LINE_TO] = -1;
        return o;
    }

    private static void item(FeedTick t, int key, int id, int x, int y, int amount, long owner, long killer, long killedBy,
            long spawned, long publicFrom) {
        item(t, key, id, x, y, amount, owner, killer, killedBy, spawned, publicFrom, false);
    }

    private static void item(FeedTick t, int key, int id, int x, int y, int amount, long owner, long killer, long killedBy,
            long spawned, long publicFrom, boolean ownerOnly) {
        int o = t.addItem();
        int[] r = t.item;
        r[o + FeedTick.G_KEY] = key;
        r[o + FeedTick.G_ID] = id;
        r[o + FeedTick.G_X] = x;
        r[o + FeedTick.G_Y] = y;
        r[o + FeedTick.G_AMOUNT] = amount;
        r[o + FeedTick.G_OWNER_ONLY] = ownerOnly ? 1 : 0;
        long[] l = t.itemLong;
        int lo = (o / FeedTick.ITEM) * FeedTick.ITEM_LONGS;
        l[lo + FeedTick.GL_OWNER] = owner;
        l[lo + FeedTick.GL_KILLER] = killer;
        l[lo + FeedTick.GL_KILLED_BY] = killedBy;
        l[lo + FeedTick.GL_SPAWNED] = spawned;
        l[lo + FeedTick.GL_PUBLIC_FROM] = publicFrom;
    }

    private static FeedTick sample(long tick, boolean full) {
        FeedTick t = new FeedTick();
        t.reset(tick, full);
        t.gameTime = 1_000_000L + tick * 640;
        return t;
    }

    private static String delta(EngineWire w) {
        EngineFrames.Out o = new EngineFrames.Out();
        w.appendDelta(o);
        return HexFormat.of().formatHex(o.toByteArray());
    }

    private static String snapshot(EngineWire w) {
        EngineFrames.Out o = new EngineFrames.Out();
        w.appendSnapshot(o);
        return HexFormat.of().formatHex(o.toByteArray());
    }

    @Test
    void a_session_is_a_snapshot_then_deltas_of_what_changed_then_a_snapshot_of_where_they_left_it() {
        EngineWire w = new EngineWire();
        assertEquals(false, w.hasDelta() || w.hasSnapshot(), "none before the first sample");

        // Tick 10: the first sample, full, is a snapshot alone: no delta has a sample before it.
        // Alice, an iron man in party 1, says hi; NPC 0 tells her something; item 2 no one's, of an id only ever its owner's.
        FeedTick t = sample(10, true);
        int a = player(t, 3, "alice", ALICE, 120, 648, 2, FeedTick.NEW, 5);
        t.player[a + FeedTick.P_IRON_MAN] = 1;
        t.player[a + FeedTick.P_PARTY] = 1;
        t.player[a + FeedTick.P_LOOK_BYTES] = 40;
        says(t, a, 0, -1, "hi");
        player(t, 7, "bob", BOB, 122, 650, 4, FeedTick.NEW | FeedTick.IN_COMBAT, 6);
        int n = npc(t, 0, 11, 130, 640, 1, FeedTick.NEW, 3);
        t.npc[n + FeedTick.N_LINE] = FeedTick.LINE | FeedTick.LINE_TO_PLAYER;
        t.npc[n + FeedTick.N_LINE_TO] = 3;
        t.npcRefs[(n / FeedTick.NPC) * FeedTick.NPC_REFS + 1] = "Hello there";
        npc(t, 5, 3, 131, 641, 0, FeedTick.NEW | FeedTick.RESPAWNING, 4);
        item(t, 1, 10, 121, 648, 25, ALICE, -1, -1, 999_000, 1_063_001);
        item(t, 2, 20, 123, 649, 1, 0, -1, -1, 900_000, Long.MIN_VALUE, true);
        t.scenery(0, 125, 650, 0, FeedTick.SC_NONE, 1 << 3 | 2, null);
        t.chat(FeedTick.PUBLIC, "alice", 3, null, "hi");
        w.sample(t);
        assertEquals(false, w.hasDelta());
        check("world-snapshot", snapshot(w));

        // Tick 11: alice stepped east, bob took 3 damage and joined her party, sharing its loot, NPC 0 fights bob, took 2
        // and is shot at by him, item 2 taken, item 3 a pile its killer sees and no one else ever.
        t = sample(11, false);
        a = player(t, 3, "alice", ALICE, 121, 648, 2, FeedTick.MOVED, 9);
        t.player[a + FeedTick.P_IRON_MAN] = 1;
        t.player[a + FeedTick.P_PARTY] = 1;
        t.player[a + FeedTick.P_LOOK_BYTES] = 40;
        int b = player(t, 7, "bob", BOB, 122, 650, 4, FeedTick.IN_COMBAT | FeedTick.SHARES_LOOT, 6);
        t.player[b + FeedTick.P_PARTY] = 1;
        t.player[b + FeedTick.P_DAMAGE] = 3;
        t.player[b + FeedTick.P_OPPONENT] = 1 << 1 | 1;
        n = npc(t, 0, 11, 130, 640, 8, FeedTick.IN_COMBAT, 3);
        t.npc[n + FeedTick.N_DAMAGE] = 2;
        t.npc[n + FeedTick.N_OPPONENT] = 8 << 1;
        t.projectile(2, 7, 0, 5);
        t.itemGone(2);
        item(t, 3, 30, 124, 650, 1, BOB, ALICE, BOB, 1_007_040, Long.MAX_VALUE, true);
        w.sample(t);
        assertEquals(true, w.hasDelta() && !w.hasSnapshot());
        check("world-delta-11", delta(w));

        // Tick 12: bob left and carol took an index, NPC 5 gone, NPC 0 turned and teleports, alice invisible, the place
        // back as it booted and a wall changed.
        // Carol, logging out, said a muted line to NPC 0 that a plugin wrote for her.
        t = sample(12, false);
        a = player(t, 3, "alice", ALICE, 121, 648, 2, FeedTick.HIDDEN, 9);
        t.player[a + FeedTick.P_IRON_MAN] = 1;
        t.player[a + FeedTick.P_PARTY] = 1;
        t.player[a + FeedTick.P_LOOK_BYTES] = 40;
        t.playerGone(7);
        int c = player(t, 9, "carol", CAROL, 140, 660, 0, FeedTick.NEW | FeedTick.TELEPORTING | FeedTick.LOGGED_OUT, 12);
        says(t, c, FeedTick.LINE_MUTED | FeedTick.LINE_PLUGIN | FeedTick.LINE_TO_NPC, 0, "Can I come?");
        npc(t, 0, 11, 130, 640, 9, FeedTick.IN_COMBAT | FeedTick.TELEPORTING, 3);
        t.npcGone(5);
        t.scenery(0, 125, 650, 0, 1 << 3 | 2, 1 << 3 | 2, "Tree");
        t.scenery(1, 126, 651, 1, 7 << 3 | 1, 2 << 3 | 1, "Door");
        t.chat(FeedTick.PRIVATE, "carol", 9, "alice", "psst");
        w.sample(t);
        check("world-delta-12", delta(w));

        // Tick 13: the recorder's full sample of the world, alice's step east since: a snapshot, and a delta whose gone
        // are what the sample lacks (the door back as it booted, item 1 taken).
        t = sample(13, true);
        a = player(t, 3, "alice", ALICE, 122, 648, 2, FeedTick.HIDDEN, 10);
        t.player[a + FeedTick.P_IRON_MAN] = 1;
        t.player[a + FeedTick.P_PARTY] = 1;
        t.player[a + FeedTick.P_LOOK_BYTES] = 40;
        player(t, 9, "carol", CAROL, 140, 660, 0, FeedTick.TELEPORTING | FeedTick.LOGGED_OUT, 12);
        npc(t, 0, 11, 130, 640, 9, FeedTick.IN_COMBAT | FeedTick.TELEPORTING, 3);
        item(t, 3, 30, 124, 650, 1, BOB, ALICE, BOB, 1_007_040, Long.MAX_VALUE, true);
        w.sample(t);
        assertEquals(true, w.hasDelta() && w.hasSnapshot());
        check("world-delta-13", delta(w));
        check("world-snapshot-13", snapshot(w));
    }

    @Test
    void a_failed_sample_sends_nothing_and_none_follows_until_a_full_one() {
        EngineWire w = new EngineWire();
        FeedTick t = sample(1, true);
        player(t, 3, "alice", ALICE, 120, 648, 2, FeedTick.NEW, 5);
        w.sample(t);
        w.sent();
        w.failed();
        assertEquals(false, w.hasDelta() || w.hasSnapshot());
        t = sample(2, false);
        player(t, 3, "alice", ALICE, 121, 648, 2, 0, 6);
        w.sample(t);
        assertEquals(false, w.hasDelta() || w.hasSnapshot(), "a delta has nothing to build on");
        t = sample(3, true);
        player(t, 3, "alice", ALICE, 121, 648, 2, 0, 6);
        w.sample(t);
        assertEquals(true, w.hasSnapshot() && !w.hasDelta());
    }

    @Test
    void a_link_gets_deltas_only_after_a_snapshot_and_asks_again_for_one() {
        fastrsc.server.net.EngineLinks hub = new fastrsc.server.net.EngineLinks(line -> {});
        fastrsc.server.net.EngineWorld world = hub.attach(3, 640, e -> {}, () -> 1, new fastrsc.server.net.EngineWorld.Hooks() {
            public int clientVersion() {
                return 10009;
            }

            public byte[] limits() {
                return new byte[0];
            }

            public boolean self(fastrsc.server.net.Connection c, int[] out) {
                return false;
            }

            public void log(String line) {}
        });
        java.util.List<byte[]> bodies = new java.util.ArrayList<>();
        fastrsc.server.net.HostedWire.EngineEnd engine = new fastrsc.server.net.HostedWire.EngineEnd();
        fastrsc.server.net.EngineLink link = hub.open(fastrsc.server.net.HostedWire.Trusted.grant(), new fastrsc.server.net.EngineLink.Peer() {
            public void write(byte[] bytes) {
                engine.feed(bytes, 0, bytes.length, f -> bodies.add(f.body()));
            }

            public void close() {}
        }, -1, -1);
        assertEquals(false, world.served());
        byte[] hello = engine.write(EngineFrames.frame(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL).toByteArray()));
        link.feed(hello, 0, hello.length);
        assertEquals(true, world.served());
        assertEquals(true, world.wantsSnapshot());

        EngineWire w = new EngineWire();
        FeedTick t = sample(1, true);
        player(t, 3, "alice", ALICE, 120, 648, 2, FeedTick.NEW, 5);
        w.sample(t);
        t = sample(2, false);
        player(t, 3, "alice", ALICE, 121, 648, 2, 0, 6);
        w.sample(t);
        world.tickEnd(2, w);
        assertEquals(EngineWire.NONE, worldKind(bodies.getLast()), "no delta before a snapshot");
        assertEquals(true, world.wantsSnapshot());

        t = sample(3, true);
        player(t, 3, "alice", ALICE, 121, 648, 2, 0, 6);
        w.sample(t);
        world.tickEnd(3, w);
        assertEquals(EngineWire.SNAPSHOT, worldKind(bodies.getLast()));
        assertEquals(false, world.wantsSnapshot());
        world.tickEnd(4, w);
        assertEquals(EngineWire.NONE, worldKind(bodies.getLast()), "a tick not sampled has none");
        t = sample(5, false);
        player(t, 3, "alice", ALICE, 122, 648, 2, 0, 7);
        w.sample(t);
        world.tickEnd(5, w);
        assertEquals(EngineWire.DELTA, worldKind(bodies.getLast()));

        byte[] ask = engine.write(EngineFrames.frame(EngineFrames.COMMANDS,
                new EngineFrames.Out().u16(3).u32(1).u32(1).u8(EngineFrames.SNAPSHOT).u32(0).u16(0).toByteArray()));
        link.feed(ask, 0, ask.length);
        assertEquals(true, world.wantsSnapshot());
        t = sample(6, false);
        player(t, 3, "alice", ALICE, 123, 648, 2, 0, 8);
        w.sample(t);
        world.tickEnd(6, w);
        assertEquals(EngineWire.NONE, worldKind(bodies.getLast()), "no delta once a snapshot is asked for");
    }

    /** The WORLD section's kind of a TICK body with no seats and no controls. */
    private static int worldKind(byte[] tick) {
        EngineFrames.In in = new EngineFrames.In(tick);
        in.bytes(6);
        assertEquals(0, in.u16());
        assertEquals(0, in.u16());
        return in.u8();
    }

    private static void check(String name, String hex) {
        assertEquals(vector(name), hex, name + ": the vector differs from what is written now");
    }

    /** The vectors the engine's side is held to as well. */
    private static String vector(String name) {
        try (InputStream in = EngineWireTest.class.getResourceAsStream("/fastrsc/server/net/engine-link-vectors.txt")) {
            for (String line : new String(in.readAllBytes(), StandardCharsets.UTF_8).split("\n")) {
                if (line.startsWith(name + "\t")) {
                    return line.substring(name.length() + 1);
                }
            }
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        return "no vector " + name;
    }
}
