package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.world.spawn.NpcLoc;
import java.lang.reflect.RecordComponent;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * What a client draws over the mobs in its lists stays within its overhead slots each frame.
 * Deliberate deviations (design §2, U254, U255, U256): health bars and action bubbles past them are not sent, the viewer's own and its fight's
 * always are, the nearest first; chat lines past them wait in order in a bounded queue whose oldest goes when it is full;
 * a mob whose held overheads find no room stays out of the view; a crowd within the slots is sent what it is sent with
 * none. Needs {@code -Dfastrsc.dataRoot}.
 */
class OverheadCapsTest {

    private static final ClientProfile R235 = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
    private static final int X = 140;
    private static final int Y = 668;
    private static final int NPC_ID = 11;
    private static final int SEND_UPDATE_PLAYERS = 234;
    private static final int SEND_UPDATE_NPC = 104;

    /** The client's own timers, in whole ticks of 32 logic cycles: a bar's 200 cycles, a bubble's and a line's 150. */
    private static final int[] CLIENT_TICKS = {7, 5, 5};

    /** A player update's or an NPC update's entry: its mob's index, its type, a line's text. */
    private record Entry(int index, int type, String text) {}

    /** A world about the viewer, its players and NPCs, and what its client was sent. */
    private static final class Scene {
        final GameWorld world;
        final Player viewer;
        final List<Player> players = new ArrayList<>();
        final List<Npc> npcs = new ArrayList<>();
        final ViewUpdater view;
        /** The client's model: by kind, each player's and NPC's timer in ticks, counted down while in view. */
        final List<Map<Integer, Integer>> playerTimers = List.of(new HashMap<>(), new HashMap<>(), new HashMap<>());
        final List<Map<Integer, Integer>> npcTimers = List.of(new HashMap<>(), new HashMap<>(), new HashMap<>());
        List<Entry> playerEntries = List.of();
        List<Entry> npcEntries = List.of();
        List<byte[]> frames = List.of();

        Scene(ClientProfile profile, int players, int npcs) throws Exception {
            world = TestWorld.of("uranium.conf");
            viewer = TestWorld.player(world, "viewer", 1, X, Y);
            viewer.profile = profile;
            SkillTable skills = SkillTable.of(world.config);
            for (int i = 0; i < players; i++) {
                Player p = TestWorld.player(world, String.format("crowd%03d", i), 2 + i, X - 7 + i % 15, Y - 7 + i / 15 % 15);
                p.profile = profile;
                this.players.add(p);
            }
            for (int i = 0; i < npcs; i++) {
                int nx = X - 6 + i % 13;
                int ny = Y + 6 - i / 13 % 13;
                Npc n = new Npc(i, new NpcLoc(NPC_ID, nx, ny, nx - 3, nx + 3, ny - 3, ny + 3),
                        world.image.definitions().npc(NPC_ID), skills.minLevels());
                world.npcs[i] = n;
                world.regions.moved(n);
                this.npcs.add(n);
            }
            view = new ViewUpdater(world);
        }

        /** One tick's view; the mobs' updates of the tick reset after it, as the tick's cleanup does. */
        void tick() {
            world.skipTicks(1);
            view.startUpdates();
            view.sendUpdatePackets(viewer);
            frames = frames(viewer.out.take());
            if (viewer.profile.family() == ClientProfile.Family.R235) {
                playerEntries = entries(frames, SEND_UPDATE_PLAYERS);
                npcEntries = entries(frames, SEND_UPDATE_NPC);
                model();
            }
            for (Player p : all()) {
                p.chat = null;
                p.actionBubble = -1;
                p.damageUpdate = Mob.NO_DAMAGE;
                p.appearanceChanged = false;
                p.hasMoved = false;
            }
            for (Npc n : npcs) {
                n.chat = null;
                n.damageUpdate = Mob.NO_DAMAGE;
                n.hasMoved = false;
            }
        }

        List<Player> all() {
            List<Player> out = new ArrayList<>(players);
            out.add(viewer);
            return out;
        }

        /** The client's timers after the tick, and its draw of each kind within the slots. */
        private void model() {
            for (int kind = 0; kind < 3; kind++) {
                for (Map.Entry<Integer, Integer> e : playerTimers.get(kind).entrySet()) {
                    if (viewer.view.players.holds(e.getKey())) {
                        e.setValue(Math.max(0, e.getValue() - 1));
                    }
                }
                for (Map.Entry<Integer, Integer> e : npcTimers.get(kind).entrySet()) {
                    if (inView(e.getKey())) {
                        e.setValue(Math.max(0, e.getValue() - 1));
                    }
                }
            }
            for (Entry e : playerEntries) {
                int kind = e.type() == 0 ? Overheads.BUBBLES : e.type() == 2 ? Overheads.BARS : e.type() == 1 || e.type() == 6 ? Overheads.CHAT : -1;
                if (kind >= 0 && e.index() != viewer.index) {
                    playerTimers.get(kind).put(e.index(), CLIENT_TICKS[kind]);
                }
            }
            for (Entry e : npcEntries) {
                int kind = e.type() == 1 ? Overheads.CHAT : Overheads.BARS;
                npcTimers.get(kind).put(e.index(), CLIENT_TICKS[kind]);
            }
            for (int kind = 0; kind < 3; kind++) {
                int drawn = 1;
                for (Map.Entry<Integer, Integer> e : playerTimers.get(kind).entrySet()) {
                    if (e.getValue() > 0 && viewer.view.players.holds(e.getKey())) {
                        drawn++;
                    }
                }
                for (Map.Entry<Integer, Integer> e : npcTimers.get(kind).entrySet()) {
                    if (e.getValue() > 0 && inView(e.getKey())) {
                        drawn++;
                    }
                }
                assertTrue(drawn <= viewer.profile.overheadSlots(), "kind " + kind + ": the client draws " + drawn);
            }
        }

        private boolean inView(int npcIndex) {
            for (Npc n : viewer.view.npcs) {
                if (n.index == npcIndex) {
                    return true;
                }
            }
            return false;
        }

        List<Integer> of(List<Entry> entries, int type) {
            List<Integer> out = new ArrayList<>();
            for (Entry e : entries) {
                if (e.type() == type) {
                    out.add(e.index());
                }
            }
            return out;
        }

        List<String> lines(List<Entry> entries) {
            List<String> out = new ArrayList<>();
            for (Entry e : entries) {
                if (e.text() != null) {
                    out.add(e.text());
                }
            }
            return out;
        }

        Overheads overheads() {
            return viewer.view.overheads;
        }
    }

    @Test
    void bars_of_a_crowd_of_fights_stay_within_the_slots_and_the_viewers_own_fight_always_shows() throws Exception {
        Scene s = new Scene(R235, 40, 60);
        Npc opponent = s.npcs.get(59);
        s.viewer.opponent = opponent;
        opponent.opponent = s.viewer;
        opponent.sprite = 9;
        s.viewer.sprite = 8;
        for (int t = 0; t < 30; t++) {
            s.viewer.damageUpdate = 1;
            opponent.damageUpdate = 1;
            if (t % 3 == 0) {
                for (Player p : s.players) {
                    p.damageUpdate = 0;
                }
                for (Npc n : s.npcs) {
                    n.damageUpdate = 2;
                }
            }
            s.tick();
            if (t == 0) {
                assertEquals(41, s.of(s.playerEntries, 2).size(), "the viewer's own bar and the 40 players'");
                assertEquals(5, s.of(s.npcEntries, 2).size(), "the opponent's, then the 4 nearest NPCs' as far as the slots go");
            }
            assertTrue(s.of(s.playerEntries, 2).contains(s.viewer.index), t + ": the viewer's own bar");
            assertTrue(s.of(s.npcEntries, 2).contains(opponent.index), t + ": its opponent's bar");
            assertTrue(s.overheads().live(Overheads.BARS) <= 49, t + ": " + s.overheads().live(Overheads.BARS) + " live");
        }
    }

    @Test
    void bubbles_of_80_miners_go_nearest_first_and_the_viewers_own_always() throws Exception {
        Scene s = new Scene(R235, 80, 0);
        for (int t = 0; t < 20; t++) {
            s.viewer.actionBubble = 1263;
            for (Player p : s.players) {
                p.actionBubble = 156;
            }
            s.tick();
            List<Integer> sent = s.of(s.playerEntries, 0);
            assertTrue(sent.contains(s.viewer.index), t + ": the viewer's own bubble");
            if (t == 0) {
                assertEquals(50, sent.size(), "the viewer's own and 49");
                int farthestSent = 0;
                int nearestLeft = Integer.MAX_VALUE;
                for (Player p : s.players) {
                    int d = Math.max(Math.abs(p.x - X), Math.abs(p.y - Y));
                    if (sent.contains(p.index)) {
                        farthestSent = Math.max(farthestSent, d);
                    } else {
                        nearestLeft = Math.min(nearestLeft, d);
                    }
                }
                assertTrue(farthestSent <= nearestLeft, "nearest first: " + farthestSent + " sent, " + nearestLeft + " left");
            }
            assertTrue(s.overheads().live(Overheads.BUBBLES) <= 49);
        }
    }

    @Test
    void a_bubble_past_its_window_frees_its_slot() throws Exception {
        Scene s = new Scene(R235, 50, 0);
        Player late = s.players.get(49);
        for (int i = 0; i < 49; i++) {
            s.players.get(i).actionBubble = 156;
        }
        s.tick();
        assertEquals(49, s.of(s.playerEntries, 0).size(), "49 fill the slots");
        for (int t = 1; t <= Overheads.WINDOW[Overheads.BUBBLES]; t++) {
            late.actionBubble = 156;
            s.tick();
            boolean sent = s.of(s.playerEntries, 0).contains(late.index);
            assertEquals(t == Overheads.WINDOW[Overheads.BUBBLES], sent, t + ": sent only once the window has passed");
        }
    }

    @Test
    void lines_past_the_slots_wait_and_each_arrives_once_in_order() throws Exception {
        Scene s = new Scene(R235, 70, 0);
        s.tick();
        List<String> order = new ArrayList<>();
        for (Player p : s.viewer.view.players) {
            p.chat = Mob.ChatLine.typed("hi from " + p.username, null, false);
            order.add("hi from " + p.username);
        }
        assertEquals(70, order.size());
        List<String> heard = new ArrayList<>();
        for (int t = 0; t < 30; t++) {
            s.tick();
            List<String> lines = s.lines(s.playerEntries);
            if (t == 0) {
                assertEquals(45, lines.size(), "the slots but the viewer's and the pinned ones'");
                assertEquals(25, s.overheads().waiting());
            } else if (t < Overheads.WINDOW[Overheads.CHAT]) {
                assertEquals(List.of(), lines, t + ": no room until the window passes");
            }
            heard.addAll(lines);
        }
        assertEquals(order, heard, "every line once, in order");
        assertEquals(0, s.overheads().waiting());
    }

    @Test
    void a_speakers_lines_wait_behind_each_other() throws Exception {
        Scene s = new Scene(R235, 46, 0);
        s.tick();
        Player last = s.players.get(45);
        for (int i = 0; i < 45; i++) {
            Player p = s.players.get(i);
            p.chat = Mob.ChatLine.typed("fill " + i, null, false);
        }
        s.tick();
        List<String> heard = new ArrayList<>();
        for (int t = 0; t < 12; t++) {
            if (t < 3) {
                last.chat = Mob.ChatLine.typed("line " + t, null, false);
            }
            s.tick();
            for (Entry e : s.playerEntries) {
                if (e.index() == last.index && e.text() != null) {
                    heard.add(t + " " + e.text());
                }
            }
        }
        int open = Overheads.WINDOW[Overheads.CHAT] - 1;
        assertEquals(List.of(open + " line 0", (open + 1) + " line 1", (open + 2) + " line 2"), heard,
                "the first once the slots free, then one a tick, in order");
    }

    @Test
    void a_full_queue_drops_its_oldest_line() throws Exception {
        Scene s = new Scene(R235, 45 + 51, 0);
        s.tick();
        for (int i = 0; i < 45; i++) {
            s.players.get(i).chat = Mob.ChatLine.typed("fill " + i, null, false);
        }
        s.tick();
        assertEquals(45, s.overheads().live(Overheads.CHAT));
        List<String> waiting = new ArrayList<>();
        Player late = s.players.get(95);
        for (Player p : s.viewer.view.players) {
            int i = s.players.indexOf(p);
            if (i >= 45 && p != late) {
                p.chat = Mob.ChatLine.typed("wait " + i, null, false);
                waiting.add("wait " + i);
            }
        }
        assertEquals(50, waiting.size());
        s.tick();
        assertEquals(50, s.overheads().waiting(), "the queue holds the client's slots of lines");
        late.chat = Mob.ChatLine.typed("late", null, false);
        s.tick();
        assertEquals(50, s.overheads().waiting(), "still full");
        waiting.removeFirst();
        waiting.add("late");
        List<String> heard = new ArrayList<>();
        for (int t = 0; t < 40; t++) {
            s.tick();
            heard.addAll(s.lines(s.playerEntries));
        }
        assertEquals(waiting, heard, "the oldest dropped, the rest and the new one in order");
    }

    @Test
    void the_viewers_own_line_and_one_said_to_it_never_wait() throws Exception {
        Scene s = new Scene(R235, 50, 1);
        Npc talker = s.npcs.getFirst();
        s.tick();
        for (int i = 0; i < 50; i++) {
            s.players.get(i).chat = Mob.ChatLine.typed("fill " + i, null, false);
        }
        s.tick();
        assertTrue(s.overheads().waiting() > 0, "the slots are full");
        s.viewer.chat = Mob.ChatLine.typed("mine", null, false);
        s.viewer.pluginChat = true;
        talker.chat = new Mob.ChatLine("hello viewer", s.viewer, false, false);
        s.tick();
        assertTrue(s.lines(s.playerEntries).contains("mine"), "the viewer's own line");
        assertTrue(s.lines(s.npcEntries).contains("hello viewer"), "the line said to it");
    }

    @Test
    void a_mob_whose_held_line_finds_no_room_stays_out_of_the_view() throws Exception {
        Scene s = new Scene(R235, 46, 0);
        Player walker = s.players.get(45);
        s.tick();
        walker.chat = Mob.ChatLine.typed("bye", null, false);
        s.tick();
        walker.x = X + 30;
        walker.hasMoved = true;
        s.world.regions.moved(walker);
        s.tick();
        assertFalse(s.viewer.view.players.contains(walker), "out of range");
        for (int i = 0; i < 45; i++) {
            s.players.get(i).chat = Mob.ChatLine.typed("fill " + i, null, false);
        }
        s.tick();
        walker.x = X + 1;
        walker.hasMoved = true;
        s.world.regions.moved(walker);
        int back = -1;
        for (int t = 0; t < 12 && back < 0; t++) {
            s.tick();
            if (s.viewer.view.players.contains(walker)) {
                back = t;
            }
        }
        assertEquals(Overheads.WINDOW[Overheads.CHAT], back, "back in view the tick after its held line has a slot");
    }

    @Test
    void a_crowd_within_the_slots_is_sent_as_with_no_cap() throws Exception {
        Scene capped = new Scene(R235, 40, 20);
        Scene open = new Scene(withSlots(R235, 100_000), 40, 20);
        Random rng = new Random(5);
        for (int t = 0; t < 40; t++) {
            long seed = rng.nextLong();
            act(capped, new Random(seed));
            act(open, new Random(seed));
            capped.tick();
            open.tick();
            assertEquals(capped.frames.size(), open.frames.size(), t + ": frames");
            for (int i = 0; i < capped.frames.size(); i++) {
                assertArrayEquals(open.frames.get(i), capped.frames.get(i), t + ": frame " + i);
            }
        }
    }

    @Test
    void each_family_has_its_slots_and_a_custom_client_takes_149_others() throws Exception {
        for (int v : new int[] {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235}) {
            assertEquals(50, ClientProfile.of(v, ClientProfile.LoginLimits.NONE, false).overheadSlots(), v + "'s slots");
        }
        ClientProfile custom = ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false);
        assertEquals(150, custom.overheadSlots());
        Scene s = new Scene(custom, 200, 0);
        for (int t = 0; t < 3; t++) {
            for (Player p : s.players) {
                p.actionBubble = 156;
            }
            s.tick();
        }
        assertEquals(149, s.overheads().live(Overheads.BUBBLES));
    }

    /** A tick's doings within the slots: some speak, some swing, some are hit, an NPC or two speak or are hit. */
    private static void act(Scene s, Random rng) {
        for (Player p : s.players) {
            int roll = rng.nextInt(20);
            if (roll == 0) {
                p.chat = Mob.ChatLine.typed("line " + rng.nextInt(1000), null, false);
            } else if (roll == 1) {
                p.actionBubble = 156;
            } else if (roll == 2) {
                p.damageUpdate = rng.nextInt(5);
            }
        }
        for (Npc n : s.npcs) {
            int roll = rng.nextInt(30);
            if (roll == 0) {
                n.chat = new Mob.ChatLine("npc " + rng.nextInt(1000), null, false, false);
            } else if (roll == 1) {
                n.damageUpdate = rng.nextInt(3);
            }
        }
    }

    /** {@code p} with {@code slots} overhead slots. */
    private static ClientProfile withSlots(ClientProfile p, int slots) throws Exception {
        RecordComponent[] parts = ClientProfile.class.getRecordComponents();
        Object[] args = new Object[parts.length];
        Class<?>[] types = new Class<?>[parts.length];
        for (int i = 0; i < parts.length; i++) {
            types[i] = parts[i].getType();
            args[i] = parts[i].getName().equals("overheadSlots") ? slots : parts[i].getAccessor().invoke(p);
        }
        return ClientProfile.class.getDeclaredConstructor(types).newInstance(args);
    }

    /** The frames of an outbox, each a u16 of its own size, the opcode and the payload: the opcode and the payload. */
    private static List<byte[]> frames(byte[] b) {
        List<byte[]> out = new ArrayList<>();
        for (int at = 0; at < b.length; ) {
            int size = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            byte[] frame = new byte[size - 2];
            System.arraycopy(b, at + 2, frame, 0, size - 2);
            out.add(frame);
            at += size;
        }
        return out;
    }

    /** The 235 entries of the frames of {@code opcode}, in order. */
    private static List<Entry> entries(List<byte[]> frames, int opcode) {
        List<Entry> out = new ArrayList<>();
        for (byte[] f : frames) {
            assertTrue(f.length <= 5000, "a packet within the client's buffer");
            if ((f[0] & 0xFF) != opcode) {
                continue;
            }
            int count = (f[1] & 0xFF) << 8 | f[2] & 0xFF;
            int at = 3;
            for (int i = 0; i < count; i++) {
                int index = (f[at] & 0xFF) << 8 | f[at + 1] & 0xFF;
                int type = f[at + 2] & 0xFF;
                at += 3;
                String text = null;
                if (opcode == SEND_UPDATE_NPC) {
                    if (type == 1) {
                        at += 2;
                        text = line(f, at);
                        at += ChatCipher.encode(text).length;
                    } else {
                        at += 3;
                    }
                } else {
                    switch (type) {
                        case 0 -> at += 2;
                        case 1, 6 -> {
                            at += type == 1 ? 1 : 0;
                            text = line(f, at);
                            at += ChatCipher.encode(text).length;
                        }
                        case 2 -> at += 3;
                        case 5 -> {
                            at += 2;
                            at = zeroQuotedEnd(f, zeroQuotedEnd(f, at));
                            at += 1 + (f[at] & 0xFF) + 6;
                        }
                        default -> throw new AssertionError("an entry of type " + type);
                    }
                }
                out.add(new Entry(index, type, text));
            }
            assertEquals(f.length, at, "the packet ends after its count of entries");
        }
        return out;
    }

    private static String line(byte[] f, int at) {
        byte[] rest = new byte[f.length - at];
        System.arraycopy(f, at, rest, 0, rest.length);
        return ChatCipher.decode(rest);
    }

    private static int zeroQuotedEnd(byte[] b, int at) {
        assertEquals(0, b[at]);
        int i = at + 1;
        while (b[i] != 0) {
            i++;
        }
        return i + 1;
    }
}
