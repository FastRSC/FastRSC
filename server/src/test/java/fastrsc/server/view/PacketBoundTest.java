package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.ViewGenerator;
import fastrsc.server.protocol.ViewGenerators;
import fastrsc.world.spawn.NpcLoc;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * No packet a client is sent passes its read buffer, 5,000 bytes for an authentic client and 30,000 for the custom
 * client, a deliberate deviation (design §2, U258): a list the client reads entry by entry goes on in another packet of
 * the same tick, a message is cut to what fits, and a frame
 * still past the buffer is a programming bug, never sent. Needs {@code -Dfastrsc.dataRoot}.
 */
class PacketBoundTest {

    private static final int COINS = 10;
    private static final int GROUND_ITEMS = 99;
    private static final int SCENERY = 48;
    private static final int NPC_UPDATE = 104;
    private static final int BANK_OPEN = 42;

    /** A client of {@code version}; a custom one with the limits its login sends, so it is shown every item. */
    private static ClientProfile profile(int version) {
        ClientProfile.LoginLimits limits = version > 10000 ? new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false)
                : ClientProfile.LoginLimits.NONE;
        return ClientProfile.of(version, limits, false);
    }

    /** The frames of an outbox in the custom framing (a u16 of the frame's own size, the opcode, the payload). */
    private static List<byte[]> frames(Outbox o) {
        byte[] b = o.take();
        List<byte[]> out = new ArrayList<>();
        for (int at = 0; at < b.length; ) {
            int size = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            out.add(java.util.Arrays.copyOfRange(b, at + 2, at + size));
            at += size;
        }
        return out;
    }

    private static List<byte[]> of(List<byte[]> frames, int opcode) {
        return frames.stream().filter(f -> (f[0] & 0xFF) == opcode).toList();
    }

    private static void within(List<byte[]> frames, int limit) {
        for (byte[] f : frames) {
            assertTrue(f.length <= limit, "a packet of " + f.length + " bytes, opcode " + (f[0] & 0xFF) + ", past the client's " + limit);
        }
    }

    /** An outbox whose frames a {@code version} client's generator writes, in the custom framing, bounded at its buffer. */
    private static Outbox outbox(int version, List<String> oversized) {
        ClientProfile.Family f = ClientProfile.Family.of(version);
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.CUSTOM, Codecs.generator(f, null));
        o.bound(profile(version).maxPacketLength(), oversized::add);
        return o;
    }

    /**
     * The scenery a view adds, 2,000 entries for a 235 client and 8,000 for the custom client: packets of the same opcode,
     * each within the buffer, whose entries in order are the ones an unbounded packet would hold.
     */
    @ParameterizedTest
    @ValueSource(ints = {235, 10010})
    void aSceneryListPastTheBufferGoesOnInAnotherPacket(int version) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        ClientProfile profile = profile(version);
        ViewGenerator g = new ViewGenerators(world).of(profile);
        int n = version == 235 ? 2000 : 8000;
        Outbox bounded = new Outbox();
        Outbox whole = new Outbox();
        g.sceneryBegin(bounded);
        g.sceneryBegin(whole);
        for (int i = 0; i < n; i++) {
            int at = bounded.position();
            g.sceneryAdded(bounded, 1 + i % 300, i % 31 - 15, i / 31 % 31 - 15, i % 8);
            bounded.entry(at, profile.maxPacketLength());
            g.sceneryAdded(whole, 1 + i % 300, i % 31 - 15, i / 31 % 31 - 15, i % 8);
        }
        g.handlerEnd(bounded, true);
        g.handlerEnd(whole, true);
        List<byte[]> split = frames(bounded);
        byte[] one = frames(whole).getFirst();
        assertTrue(one.length > profile.maxPacketLength(), "the list passes the buffer whole");
        assertTrue(split.size() > 1, "it goes in more than one packet");
        within(split, profile.maxPacketLength());
        java.io.ByteArrayOutputStream read = new java.io.ByteArrayOutputStream();
        int entry = version == 235 ? 4 : 5;
        for (byte[] f : split) {
            assertEquals(SCENERY, f[0] & 0xFF);
            assertEquals(0, (f.length - 1) % entry, "a packet holds whole entries");
            read.write(f, 1, f.length - 1);
        }
        assertArrayEquals(java.util.Arrays.copyOfRange(one, 1, one.length), read.toByteArray(),
                "the client, reading each packet's entries in order, applies the whole list");
    }

    /** The ground items in view, every one a packet holds, within the buffer, and as many as the view knows. */
    @ParameterizedTest
    @ValueSource(ints = {235, 10010})
    void groundItemsInViewFitTheBuffer(int version) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = TestWorld.player(world, "viewer", 1, 120, 648);
        p.profile = profile(version);
        p.appearanceChanged = false;
        int n = version == 235 ? 2000 : 8000;
        for (int i = 0; i < n; i++) {
            GroundItem gi = new GroundItem(COINS, 1, false, 0, world.gameTime() - 1_000_000, 110 + i % 21, 638 + i / 21 % 21, null);
            world.ground.add(gi);
            world.regions.add(gi);
        }
        ViewUpdater view = new ViewUpdater(world);
        view.startUpdates();
        view.sendUpdatePackets(p);
        List<byte[]> items = of(frames(p.out), GROUND_ITEMS);
        within(items, p.profile.maxPacketLength());
        int read = 0;
        for (byte[] f : items) {
            assertEquals(0, (f.length - 1) % 4, "a packet holds whole entries");
            for (int at = 1; at < f.length; at += 4) {
                assertEquals(COINS, (f[at] & 0xFF) << 8 | f[at + 1] & 0xFF);
                read++;
            }
        }
        assertEquals(p.view.items.size(), read, "the client is told of every item the view knows");
    }

    /** 255 NPCs speaking long lines to a 235 viewer: NPC updates of the same tick, each within the buffer and counted. */
    @Test
    void npcUpdatesPastTheBufferGoOnInAnotherPacket() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = TestWorld.player(world, "viewer", 1, 120, 648);
        p.profile = profile(235);
        SkillTable skills = SkillTable.of(world.config);
        String line = "x".repeat(70) + " the long line every NPC in view says at once, " + "y".repeat(60);
        List<Npc> chats = new ArrayList<>();
        for (int i = 1; i <= 255; i++) {
            Npc npc = new Npc(i, new NpcLoc(11, 121, 648, 118, 124, 645, 651), world.image.definitions().npc(11), skills.minLevels());
            npc.chat = new Mob.ChatLine(line, null, false, false);
            chats.add(npc);
        }
        ViewGenerator g = new ViewGenerators(world).of(p.profile);
        Outbox o = new Outbox();
        g.npcUpdates(o, p, chats, List.of(), List.of(), List.of());
        List<byte[]> updates = of(frames(o), NPC_UPDATE);
        assertTrue(updates.size() > 1, "more than one packet");
        within(updates, 5000);
        int entry = 5 + ChatCipher.encode(line).length;
        List<Integer> indices = new ArrayList<>();
        for (byte[] f : updates) {
            int count = (f[1] & 0xFF) << 8 | f[2] & 0xFF;
            assertEquals(3 + count * entry, f.length, "a packet's count is the entries it holds");
            for (int at = 3; at < f.length; at += entry) {
                indices.add((f[at] & 0xFF) << 8 | f[at + 1] & 0xFF);
            }
        }
        List<Integer> want = new ArrayList<>();
        for (int i = 1; i <= 255; i++) {
            want.add(i);
        }
        assertEquals(want, indices, "every NPC's line, in order");
    }

    /** A message past the buffer is sent cut to the most that fits; one within it is sent as it is. */
    @Test
    void aMessagePastTheBufferIsCutToWhatFits() {
        List<String> oversized = new ArrayList<>();
        Outbox o = outbox(235, oversized);
        o.send(new Outbound.ServerMessage(0, 0, "a".repeat(10_000)));
        List<byte[]> sent = frames(o);
        assertEquals(1, sent.size());
        assertEquals(5000, sent.getFirst().length, "the type, its flags and the text zero-quoted, to the buffer's end");
        assertEquals("a".repeat(4995), new String(sent.getFirst(), 4, 4995, StandardCharsets.UTF_8));

        Outbox custom = outbox(10010, oversized);
        custom.send(new Outbound.Box(true, "b".repeat(40_000)));
        byte[] box = frames(custom).getFirst();
        assertEquals(30_000, box.length, "the custom client's box, to its buffer's end");

        Outbox bounded = outbox(235, oversized);
        Outbox unbounded = new Outbox();
        unbounded.plain(Codecs.Framing.CUSTOM, Codecs.generator(ClientProfile.Family.R235, null));
        Outbound.ServerMessage within = new Outbound.ServerMessage(0, 0, "c".repeat(4000));
        bounded.send(within);
        unbounded.send(within);
        assertArrayEquals(unbounded.take(), bounded.take(), "a message within the buffer is sent as ever");
        assertEquals(List.of(), oversized);
    }

    /** A 235 ignore list of 100 entries with former names is sent its first entries that fit. */
    @Test
    void anIgnoreListPastTheBufferIsSentItsFirstEntries() {
        List<String> oversized = new ArrayList<>();
        Outbox o = outbox(235, oversized);
        List<String> names = new ArrayList<>();
        List<String> formers = new ArrayList<>();
        for (int i = 0; i < 100; i++) {
            names.add(String.format("ignoredname%d", i % 10));
            formers.add(String.format("formername%02d", i));
        }
        o.send(new Outbound.IgnoreList(names, formers));
        byte[] f = frames(o).getFirst();
        int count = f[1] & 0xFF;
        int entry = 4 * (12 + 2);
        assertEquals((5000 - 2) / entry, count, "as many entries as fit");
        assertEquals(2 + count * entry, f.length);
        assertEquals("formername00", new String(f, 2 + 2 * 14 + 1, 12, StandardCharsets.UTF_8), "the first entry first");
        assertEquals(List.of(), oversized);
    }

    /** A frame past the buffer that nothing cuts is never sent, and is told as a programming bug. */
    @Test
    void aFramePastTheBufferIsAProgrammingBugAndNeverSent() {
        List<String> oversized = new ArrayList<>();
        Outbox o = outbox(235, oversized);
        o.send(new Outbound.ServerMessage(0, 0, "before"));
        byte[] before = o.take();
        o.send(new Outbound.ServerMessage(0, 0, "before"));
        o.send(new Outbound.Built(BANK_OPEN, new byte[6000]));
        assertEquals(1, oversized.size(), "told once: " + oversized);
        assertArrayEquals(before, o.take(), "the frame is not sent, the one before it is");

        o.begin(SCENERY);
        o.write(new byte[5000]);
        o.end();
        assertEquals(2, oversized.size(), "a frame ended past the buffer is told too");
        assertEquals(0, o.take().length);

        Outbox unbound = new Outbox();
        unbound.begin(SCENERY);
        unbound.write(new byte[6000]);
        try {
            unbound.end();
        } catch (IllegalStateException e) {
            throw new AssertionError("an outbox not yet bound holds any frame", e);
        }
    }
}
