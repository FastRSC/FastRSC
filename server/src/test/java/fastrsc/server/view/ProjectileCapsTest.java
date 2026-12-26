package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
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
 * The projectiles in flight a client draws stay within its projectile slots each frame, so that its scene's sprites
 * stay within its 1,000: a deliberate deviation (design §2, U261). Past them the viewer's own and those aimed at it are
 * sent, then the nearest; a caster whose last is in flight still goes again; a view within the slots is sent what it is
 * sent with none. Needs {@code -Dfastrsc.dataRoot}.
 */
class ProjectileCapsTest {

    private static final ClientProfile R235 = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
    private static final ClientProfile CUSTOM = ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false);
    private static final int X = 140;
    private static final int Y = 668;
    private static final int NPC_ID = 11;
    private static final int SEND_UPDATE_PLAYERS = 234;
    private static final int MAGIC = 1;

    /** The client's own timer, 40 logic cycles, in whole ticks of 32. */
    private static final int CLIENT_TICKS = 2;

    /** A player update's entry: its player's index and its type. */
    private record Entry(int index, int type) {}

    /** A world about the viewer, its players and NPCs, and what its client was sent. */
    private static final class Scene {
        final GameWorld world;
        final Player viewer;
        final List<Player> players = new ArrayList<>();
        final List<Npc> npcs = new ArrayList<>();
        final ViewUpdater view;
        /** The client's model: each player's projectile timer in ticks, counted down while in view. */
        final Map<Integer, Integer> timers = new HashMap<>();
        List<Entry> entries = List.of();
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

        /** One tick's view; the mobs' projectiles of the tick reset after it, as the tick's cleanup does. */
        void tick() {
            world.skipTicks(1);
            view.startUpdates();
            view.sendUpdatePackets(viewer);
            frames = frames(viewer.out.take());
            if (viewer.profile.family() == ClientProfile.Family.R235) {
                entries = entries(frames);
                model();
            }
            for (Player p : players) {
                p.projectile = null;
                p.hasMoved = false;
            }
            viewer.projectile = null;
            for (Npc n : npcs) {
                n.projectile = null;
                n.hasMoved = false;
            }
        }

        /** The client's timers after the tick, and its draw of the projectiles within the slots. */
        private void model() {
            for (Map.Entry<Integer, Integer> e : timers.entrySet()) {
                if (viewer.view.players.holds(e.getKey())) {
                    e.setValue(Math.max(0, e.getValue() - 1));
                }
            }
            for (Entry e : entries) {
                if ((e.type() == 3 || e.type() == 4) && e.index() != viewer.index) {
                    timers.put(e.index(), CLIENT_TICKS);
                }
            }
            int drawn = 1;
            for (Map.Entry<Integer, Integer> e : timers.entrySet()) {
                if (e.getValue() > 0 && viewer.view.players.holds(e.getKey())) {
                    drawn++;
                }
            }
            assertTrue(drawn <= viewer.profile.projectileSlots(), "the client draws " + drawn + " projectiles");
        }

        /** The casters of the projectiles sent this tick, by index. */
        List<Integer> shots() {
            List<Integer> out = new ArrayList<>();
            for (Entry e : entries) {
                if (e.type() == 3 || e.type() == 4) {
                    out.add(e.index());
                }
            }
            return out;
        }

        int live() {
            return viewer.view.overheads.live(Overheads.PROJECTILES);
        }
    }

    private static int distance(Mob m) {
        return Math.max(Math.abs(m.x - X), Math.abs(m.y - Y));
    }

    @Test
    void a_full_view_past_the_slots_shows_the_viewers_own_those_aimed_at_it_and_the_nearest() throws Exception {
        Scene s = new Scene(R235, 100, 1);
        Npc target = s.npcs.getFirst();
        List<Player> atViewer = List.of(s.players.get(97), s.players.get(98), s.players.get(99));
        for (int t = 0; t < 20; t++) {
            s.viewer.projectile = new Mob.Projectile(target, MAGIC);
            for (Player p : s.players) {
                p.projectile = new Mob.Projectile(atViewer.contains(p) ? s.viewer : target, MAGIC);
            }
            s.tick();
            List<Integer> sent = s.shots();
            assertTrue(sent.contains(s.viewer.index), t + ": the viewer's own");
            for (Player p : atViewer) {
                assertTrue(sent.contains(p.index), t + ": one aimed at the viewer");
            }
            if (t == 0) {
                assertEquals(1 + 3 + 42, sent.size(), "the viewer's own, the 3 aimed at it, then the 42 nearest");
                int farthestSent = 0;
                int nearestLeft = Integer.MAX_VALUE;
                for (Player p : s.players) {
                    if (atViewer.contains(p)) {
                        continue;
                    }
                    if (sent.contains(p.index)) {
                        farthestSent = Math.max(farthestSent, distance(p));
                    } else {
                        nearestLeft = Math.min(nearestLeft, distance(p));
                    }
                }
                assertTrue(farthestSent <= nearestLeft, "nearest first: " + farthestSent + " sent, " + nearestLeft + " left");
            }
            assertTrue(s.live() <= 49, t + ": " + s.live() + " live");
        }
    }

    @Test
    void a_caster_in_flight_goes_again_and_one_past_its_window_frees_its_slot() throws Exception {
        Scene s = new Scene(R235, 46, 1);
        Npc target = s.npcs.getFirst();
        Player late = s.players.get(45);
        for (int i = 0; i < 45; i++) {
            s.players.get(i).projectile = new Mob.Projectile(target, MAGIC);
        }
        s.tick();
        assertEquals(45, s.shots().size(), "45 fill the slots past the viewer's own and the 4 kept");
        Player again = s.players.getFirst();
        for (int t = 1; t <= Overheads.WINDOW[Overheads.PROJECTILES]; t++) {
            late.projectile = new Mob.Projectile(target, MAGIC);
            if (t == 1) {
                again.projectile = new Mob.Projectile(target, MAGIC);
            }
            s.tick();
            List<Integer> sent = s.shots();
            if (t == 1) {
                assertTrue(sent.contains(again.index), "one in flight still goes again");
            }
            assertEquals(t == Overheads.WINDOW[Overheads.PROJECTILES], sent.contains(late.index),
                    t + ": sent only once a slot is free");
        }
    }

    @Test
    void a_view_within_the_slots_is_sent_as_with_no_cap() throws Exception {
        for (ClientProfile profile : new ClientProfile[] {R235, CUSTOM}) {
            Scene capped = new Scene(profile, 40, 20);
            Scene open = new Scene(withSlots(profile, 100_000), 40, 20);
            Random rng = new Random(9);
            for (int t = 0; t < 40; t++) {
                long seed = rng.nextLong();
                act(capped, new Random(seed));
                act(open, new Random(seed));
                capped.tick();
                open.tick();
                assertTrue(capped.live() < 45, t + ": within the slots, " + capped.live());
                assertEquals(capped.frames.size(), open.frames.size(), profile.family() + " " + t + ": frames");
                for (int i = 0; i < capped.frames.size(); i++) {
                    assertArrayEquals(open.frames.get(i), capped.frames.get(i), profile.family() + " " + t + ": frame " + i);
                }
            }
        }
    }

    @Test
    void each_family_has_its_slots_and_the_custom_client_counts_its_npcs_projectiles_too() throws Exception {
        for (int v : new int[] {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235}) {
            ClientProfile p = ClientProfile.of(v, ClientProfile.LoginLimits.NONE, false);
            assertEquals(50, p.projectileSlots(), v + "'s slots");
            assertEquals(393, p.maxGroundItems(), v + "'s ground items");
            assertTrue(1 + p.maxPlayersInView() + p.projectileSlots() + 255 + p.maxGroundItems() + 50 <= 1000, v + "'s sprites");
        }
        assertEquals(50, CUSTOM.projectileSlots());
        assertEquals(389, CUSTOM.maxGroundItems());
        assertTrue(1 + CUSTOM.maxPlayersInView() + CUSTOM.projectileSlots() + 255 + CUSTOM.maxGroundItems() + 50 <= 1000);
        for (ClientProfile profile : new ClientProfile[] {R235, CUSTOM}) {
            Scene s = new Scene(profile, 20, 60);
            for (int t = 0; t < 3; t++) {
                for (Player p : s.players) {
                    p.projectile = new Mob.Projectile(s.npcs.getLast(), MAGIC);
                }
                for (Npc n : s.npcs) {
                    n.projectile = new Mob.Projectile(s.players.getFirst(), 2);
                }
                s.tick();
            }
            assertEquals(profile == CUSTOM ? 45 : 20, s.live(), profile.family() + ": the NPCs' count only where they are shown");
        }
    }

    /** A tick's doings within the slots: some players fire at an NPC or a player, an NPC or two at a player. */
    private static void act(Scene s, Random rng) {
        for (Player p : s.players) {
            int roll = rng.nextInt(12);
            if (roll == 0) {
                p.projectile = new Mob.Projectile(s.npcs.get(rng.nextInt(s.npcs.size())), MAGIC);
            } else if (roll == 1) {
                p.projectile = new Mob.Projectile(rng.nextBoolean() ? s.viewer : s.players.get(rng.nextInt(s.players.size())), 2);
            }
        }
        for (Npc n : s.npcs) {
            if (rng.nextInt(25) == 0) {
                n.projectile = new Mob.Projectile(s.players.get(rng.nextInt(s.players.size())), 2);
            }
        }
    }

    /** {@code p} with {@code slots} projectile slots. */
    private static ClientProfile withSlots(ClientProfile p, int slots) throws Exception {
        RecordComponent[] parts = ClientProfile.class.getRecordComponents();
        Object[] args = new Object[parts.length];
        Class<?>[] types = new Class<?>[parts.length];
        for (int i = 0; i < parts.length; i++) {
            types[i] = parts[i].getType();
            args[i] = parts[i].getName().equals("projectileSlots") ? slots : parts[i].getAccessor().invoke(p);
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

    /** The 235 entries of the player updates, in order. */
    private static List<Entry> entries(List<byte[]> frames) {
        List<Entry> out = new ArrayList<>();
        for (byte[] f : frames) {
            if ((f[0] & 0xFF) != SEND_UPDATE_PLAYERS) {
                continue;
            }
            int count = (f[1] & 0xFF) << 8 | f[2] & 0xFF;
            int at = 3;
            for (int i = 0; i < count; i++) {
                int index = (f[at] & 0xFF) << 8 | f[at + 1] & 0xFF;
                int type = f[at + 2] & 0xFF;
                at += 3;
                switch (type) {
                    case 0 -> at += 2;
                    case 1, 6 -> {
                        at += type == 1 ? 1 : 0;
                        byte[] rest = new byte[f.length - at];
                        System.arraycopy(f, at, rest, 0, rest.length);
                        at += ChatCipher.encode(ChatCipher.decode(rest)).length;
                    }
                    case 2 -> at += 3;
                    case 3, 4 -> at += 4;
                    case 5 -> {
                        at += 2;
                        at = zeroQuotedEnd(f, zeroQuotedEnd(f, at));
                        at += 1 + (f[at] & 0xFF) + 6;
                    }
                    default -> throw new AssertionError("an entry of type " + type);
                }
                out.add(new Entry(index, type));
            }
            assertEquals(f.length, at, "the packet ends after its count of entries");
        }
        return out;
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
