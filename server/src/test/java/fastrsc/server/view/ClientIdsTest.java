package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.NpcAppearance;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Consumer;
import org.junit.jupiter.api.Test;

/**
 * A client is sent no id its family lacks, a deliberate deviation (design §2, U260): of a world's custom content, an NPC,
 * scenery, a boundary, an action bubble's item, a ground item (its owner's too), a worn sprite and a skill past the
 * eighteen, none reaches an authentic client, and every one reaches a custom client whose login's limits hold it, or
 * one that sent none. An authentic client is sent what it would be sent of the world without them, the worn sprite as
 * none and a colour past its palette as one in it. Needs {@code -Dfastrsc.dataRoot}.
 */
class ClientIdsTest {

    /** Custom ids: an NPC past 793, a runecraft altar past 1188, an item past 1289, a worn sprite past 228. */
    private static final int CUSTOM_NPC = 794;
    private static final int ALTAR = 1190;
    private static final int CUSTOM_ITEM = 1300;
    private static final int CUSTOM_SPRITE = 230;
    /** The Scythe's worn sprite, the last the 177 to 235 clients hold. */
    private static final int SCYTHE = 229;
    /** A boundary past 140's 112 and within 177's 213. */
    private static final int BOUNDARY = 150;
    /** Skill 18, runecraft on a world of twenty skills. */
    private static final int RUNECRAFT = 18;
    private static final int X = 220;
    private static final int Y = 440;
    private static final int[] AUTHENTIC = {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235};

    /** The custom clients: one whose login's limits hold every id, and one that sent none. */
    private static List<ClientProfile> custom() {
        return List.of(ClientProfile.of(10010, new ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 42, false), false),
                ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false));
    }

    private static List<ClientProfile> profiles() {
        List<ClientProfile> out = new ArrayList<>();
        for (int v : AUTHENTIC) {
            out.add(ClientProfile.of(v, ClientProfile.LoginLimits.NONE, false));
        }
        out.addAll(custom());
        return out;
    }

    /** A world of twenty skills, one viewer of each profile at the same tile. */
    private record Scene(GameWorld world, ViewUpdater view, List<Player> viewers) {
        static Scene of() throws Exception {
            GameWorld world = TestWorld.of("rsccabbage.conf");
            ViewUpdater view = new ViewUpdater(world);
            view.checkPacked(true);
            List<Player> viewers = new ArrayList<>();
            List<ClientProfile> profiles = profiles();
            for (int i = 0; i < profiles.size(); i++) {
                Player p = TestWorld.player(world, "viewer" + i, i, X, Y);
                p.profile = profiles.get(i);
                viewers.add(p);
            }
            return new Scene(world, view, viewers);
        }

        /** One tick's bytes for each viewer. */
        List<byte[]> tick() {
            view.startUpdates();
            List<byte[]> out = new ArrayList<>();
            for (Player p : viewers) {
                view.sendUpdatePackets(p);
                out.add(p.out.take());
            }
            world.skipTicks(1);
            return out;
        }
    }

    /** Each viewer's bytes over three ticks of a scene {@code with} changed and of one {@code without}. */
    private static List<List<byte[]>> takes(Scene s, Consumer<Scene> change) {
        change.accept(s);
        List<List<byte[]>> out = new ArrayList<>();
        for (int t = 0; t < 3; t++) {
            out.add(s.tick());
        }
        return out;
    }

    /**
     * The scene with {@code with} against the scene with {@code without}: each viewer that {@code lacks} is sent the
     * same bytes, each other one other bytes.
     */
    private static void compare(Consumer<Scene> with, Consumer<Scene> without, java.util.function.Predicate<ClientProfile> lacks)
            throws Exception {
        compare(with, without, lacks, p -> true);
    }

    /** {@link #compare(Consumer, Consumer, java.util.function.Predicate)} of the viewers {@code of} takes. */
    private static void compare(Consumer<Scene> with, Consumer<Scene> without, java.util.function.Predicate<ClientProfile> lacks,
            java.util.function.Predicate<ClientProfile> of) throws Exception {
        Scene a = Scene.of();
        Scene b = Scene.of();
        List<List<byte[]>> got = takes(a, with);
        List<List<byte[]>> plain = takes(b, without);
        for (int i = 0; i < a.viewers.size(); i++) {
            ClientProfile profile = a.viewers.get(i).profile;
            if (!of.test(profile)) {
                continue;
            }
            boolean same = true;
            for (int t = 0; t < got.size(); t++) {
                same &= Arrays.equals(got.get(t).get(i), plain.get(t).get(i));
            }
            if (lacks.test(profile)) {
                for (int t = 0; t < got.size(); t++) {
                    assertArrayEquals(plain.get(t).get(i), got.get(t).get(i), profile.family() + " is sent nothing of it, tick " + t);
                }
            } else {
                assertFalse(same, profile.family() + " (" + profile.knownLimits() + ") is sent it");
            }
        }
    }

    private static boolean authentic(ClientProfile p) {
        return p.family() != ClientProfile.Family.CUSTOM;
    }

    @Test
    void aCustomNpcIsInNoAuthenticView() throws Exception {
        Scene s = Scene.of();
        Npc n = s.world.registerNpc(new NpcLoc(CUSTOM_NPC, X + 2, Y, X + 2, X + 2, Y, Y));
        s.tick();
        for (Player p : s.viewers) {
            assertEquals(!authentic(p.profile), p.view.npcs.contains(n), p.profile.family() + " holds the NPC");
        }
        compare(c -> c.world.registerNpc(new NpcLoc(CUSTOM_NPC, X + 2, Y, X + 2, X + 2, Y, Y)), c -> { }, ClientIdsTest::authentic);
    }

    @Test
    void customSceneryAndABoundaryPastTheFamilysAreNotSent() throws Exception {
        Scene s = Scene.of();
        WorldObject altar = s.world.sceneryChanges.register(new SceneryLoc(ALTAR, X + 3, Y + 3, 0, 0));
        WorldObject door = s.world.sceneryChanges.register(new SceneryLoc(BOUNDARY, X - 3, Y - 3, 0, 1));
        s.tick();
        for (Player p : s.viewers) {
            ClientProfile.Family f = p.profile.family();
            assertEquals(!authentic(p.profile), p.view.objects.contains(altar), f + " holds the altar");
            boolean lacksDoor = authentic(p.profile) && p.profile.maxBoundaryId() < BOUNDARY;
            assertEquals(!lacksDoor, p.view.walls.contains(door), f + " holds the boundary");
        }
        compare(c -> c.world.sceneryChanges.register(new SceneryLoc(ALTAR, X + 3, Y + 3, 0, 0)), c -> { }, ClientIdsTest::authentic);
        compare(c -> c.world.sceneryChanges.register(new SceneryLoc(BOUNDARY, X - 3, Y - 3, 0, 1)), c -> { },
                p -> authentic(p) && p.maxBoundaryId() < BOUNDARY);
    }

    @Test
    void aCustomItemsBubbleAndGroundItemAreNotSent() throws Exception {
        compare(c -> bubbler(c).actionBubble = CUSTOM_ITEM, c -> bubbler(c).actionBubble = -1, ClientIdsTest::authentic);
        Scene s = Scene.of();
        List<GroundItem> own = new ArrayList<>();
        for (Player p : s.viewers) {
            own.add(s.world.placeItem(CUSTOM_ITEM, 1, false, p, X + 1, Y + 1));
        }
        s.tick();
        for (int i = 0; i < s.viewers.size(); i++) {
            Player p = s.viewers.get(i);
            assertEquals(!authentic(p.profile), p.view.items.contains(own.get(i)), p.profile.family() + " holds its own item");
        }
    }

    private static Player bubbler(Scene s) {
        Player b = TestWorld.player(s.world, "bubbler", 40, X + 1, Y);
        b.profile = custom().getFirst();
        return b;
    }

    @Test
    void wornSpritesAndColoursPastTheFamilysAreSentAsItsOwn() throws Exception {
        compare(c -> {
            Player b = bubbler(c);
            b.wornItems[1] = CUSTOM_SPRITE;
            b.hairColour = 12;
            b.topColour = 20;
        }, c -> {
            Player b = bubbler(c);
            b.wornItems[1] = 0;
            b.hairColour = 9;
            b.topColour = 14;
        }, ClientIdsTest::authentic, p -> p.family() != ClientProfile.Family.R38);
        // 38's sprites are its own conversion's, within its sprites already: of 38, only the colours are tested.
        compare(c -> {
            Player b = bubbler(c);
            b.hairColour = 12;
            b.skinColour = 20;
        }, c -> {
            Player b = bubbler(c);
            b.hairColour = 9;
            b.skinColour = NpcAppearance.nearestSkin(20, 4);
        }, ClientIdsTest::authentic);
    }

    /**
     * The Scythe's sprite, 229, its index 228 the last of the 229 sprites the 177 to 235 clients hold, is sent to them
     * and to a custom client whose login declares Client_Base's 228 (its sprites less one); 230 is sent to neither.
     */
    @Test
    void theLastSpriteAFamilyHoldsIsSent() throws Exception {
        List<ClientProfile.Family> fewer = List.of(ClientProfile.Family.R69, ClientProfile.Family.R115, ClientProfile.Family.R140);
        compare(c -> bubbler(c).wornItems[4] = SCYTHE, c -> bubbler(c).wornItems[4] = 0,
                p -> fewer.contains(p.family()), p -> p.family() != ClientProfile.Family.R38);
        compare(c -> bubbler(c).wornItems[4] = SCYTHE + 1, c -> bubbler(c).wornItems[4] = 0, ClientIdsTest::authentic,
                p -> p.family() != ClientProfile.Family.R38);
        ClientProfile base = ClientProfile.of(10010, new ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 4, false), false);
        assertEquals(SCYTHE, base.worn(SCYTHE), "Client_Base's limits hold the Scythe");
        assertEquals(0, base.worn(SCYTHE + 1), "Client_Base's limits hold no sprite past it");
    }

    @Test
    void aStatPastTheEighteenReachesOnlyACustomClient() throws Exception {
        GameWorld world = TestWorld.of("rsccabbage.conf");
        assertEquals(20, world.skills.count());
        for (ClientProfile profile : profiles()) {
            Player p = TestWorld.player(world, "p", 1, X, Y);
            p.profile = profile;
            p.send(new Outbound.Stat(RUNECRAFT, 1, 1, 0));
            p.send(new Outbound.ExperienceChange(RUNECRAFT, 1, 1, 40));
            p.send(new Outbound.Experience(RUNECRAFT, 40));
            byte[] out = p.out.take();
            assertEquals(authentic(profile), out.length == 0, profile.family() + " is sent skill 18's");
            assertEquals(!authentic(profile), profile.hasSkill(RUNECRAFT));
        }
    }
}
