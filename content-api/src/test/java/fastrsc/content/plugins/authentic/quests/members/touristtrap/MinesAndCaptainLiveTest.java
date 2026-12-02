package fastrsc.content.plugins.authentic.quests.members.touristtrap;

import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.CELL_DOOR_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.METAL_KEY;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.TOURIST_TRAP;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.holds;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickAt;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickOf;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickWhen;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two of Tourist Trap's guard scenes as Jagex's ran them. A mining slave talked to in the cave by a player out of slave
 * robes has the guards search it and take it to the cave's cell at Jagex's pacing, two, six and nine ticks from their
 * help; upstream waits three ticks a line (TouristTrap.java:1080-1084).
 * A deliberate deviation (design §2, U188).
 * From stage 9 that cell is 75,3625; upstream's is a tile off, at 74,3626 (:1086).
 * A deliberate deviation (design §2, U192).
 * The captain's guards punish a player in turn, by its count of their punishments: three warnings, then the way to the
 * desert in its three shapes, the first, the second and the rest, then two ticks a line from the cart, the water taken
 * there and the cart's line with the player in the desert; upstream draws the punishment, the shape's prefix and branch
 * and the damage, waits three ticks a line, says the cart's line before the teleport and takes no water (:3092-3145).
 * A deliberate deviation (design §2, U190).
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class MinesAndCaptainLiveTest {

    private static final int USER = 10;
    private static final String PLUGIN = "authentic.quests.members.touristtrap.TouristTrap";
    /** {@code NpcId.MINING_SLAVE}, {@code NpcId.MERCENARY_CAPTAIN}, {@code NpcId.DRAFT_MERCENARY_GUARD}. */
    private static final int MINING_SLAVE = 671;
    private static final int MERCENARY_CAPTAIN = 669;
    private static final int DRAFT_GUARD = 710;
    /** {@code NpcId.ROWDY_GUARD} and {@code NpcId.ROWDY_SLAVE}. */
    private static final int ROWDY_GUARD = 716;
    private static final int ROWDY_SLAVE = 718;
    /** {@code ItemId.FULL_WATER_SKIN} and {@code EMPTY_WATER_SKIN}. */
    private static final int FULL_WATER_SKIN = 1016;
    private static final int EMPTY_WATER_SKIN = 1085;
    private static final String CART = "You're grabed and manhandled onto a cart.";
    private static final String DUMPED = "Sometime later you're dumped in the middle of the desert.";
    private static final String CART_LEAVES = "The guards move off in the cart leaving you stranded in the desert.";
    /** The player's cache key of its count of the captain's guards' punishments, and {@code Skill.HITS}. */
    private static final String CAPTAIN_PUNISHMENTS = "captain_punishments";
    private static final int HITS = 3;

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
    }

    /** The player beside the first NPC of {@code id} near {@code x},{@code y}, its walk put off, at {@code stage}: its index. */
    private static int beside(ContentLiveWorld live, String name, int id, int x, int y, int stage) throws Exception {
        int[] npc = live.call(world -> {
            // The cave's rowdy guards and slaves pick fights, and a player fighting talks to no one.
            for (var n : world.npcs) {
                if (n != null && (n.id == ROWDY_GUARD || n.id == ROWDY_SLAVE)) {
                    world.unregisterNpc(n);
                }
            }
            for (var n : world.npcs) {
                if (n != null && n.id == id && Math.abs(n.x - x) <= 10 && Math.abs(n.y - y) <= 10) {
                    n.resetPath();
                    n.lastMovement = world.gameTime();
                    return new int[] {n.index, n.x, n.y};
                }
            }
            return null;
        });
        assertNotNull(npc, "npc " + id);
        assertNotNull(live.besideTile(name, npc[1], npc[2]), "a free tile beside npc " + id);
        live.of(name, p -> {
            p.setQuestStage(TOURIST_TRAP, stage);
            p.inventory.clear();
            return null;
        });
        live.ticks(3);
        return npc[0];
    }

    /**
     * The mines' scene, both keys held and neither drawn, as R-ded04e82 at 3:47:02.78 (server packets 54219 to 54278): the
     * guards' help two ticks after the search, the beating two after the help, the cell nine after it, at 75,3625.
     */
    @Test
    void aMiningSlaveTalkedToOutOfRobesSendsThePlayerToTheCavesCell(@TempDir Path dir) throws Exception {
        String name = GuardScene.named("mines", PLUGIN, s -> GuardScene.takes(s, false, false));
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int slave = beside(live, name, MINING_SLAVE, 69, 3606, 9);
            live.of(name, p -> {
                GuardScene.bothKeys(p);
                return null;
            });
            client.send(153, ByteBuffer.allocate(2).putShort((short) slave).array());
            long search = tickOf(live, client, "The Guards search you!");
            long help = tickOf(live, client, "Some guards rush to help their comrade.");
            long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
            long cell = tickAt(live, name, 75, 3625);
            assertEquals(2, help - search, "the guards' help after the search");
            assertEquals(2, beaten - help, "the beating after the help");
            assertEquals(9, cell - help, "the cell after the help");
            assertTrue(holds(live, name, CELL_DOOR_KEY), "the cell door key kept");
            assertTrue(holds(live, name, METAL_KEY), "the main gate key kept");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    /** The captain's guards' scenes, each in its turn by the player's count of them. */
    static final class Captain {

        private static final String ANGRY = "An angry guard approaches you and whips out his sword.";
        private static final String ROUGH = "The guards grab you and rough you up a bit.";
        private static final String BEAT = "The guards grab you and beat you up.";

        /**
         * The captain insulted by a player of {@code count} punishments before, holding {@code waterSkins} full water skins,
         * its Hits at 50: the ticks of "whips out his sword", the cart's line, the desert and {@code grab}'s line (0 for
         * none), and the damage taken by the cart's line, each shape's cart two ticks before "dumped" and the desert two
         * after that.
         */
        private static long[] toTheDesert(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int count, int waterSkins,
                String grab) throws Exception {
            int captain = beside(live, name, MERCENARY_CAPTAIN, 91, 803, 0);
            live.of(name, p -> {
                for (int i = 0; i < waterSkins; i++) {
                    p.inventory.add(new Item(FULL_WATER_SKIN, 1, false, false));
                }
                p.cache.put(CAPTAIN_PUNISHMENTS, count);
                p.level[HITS] = 50;
                p.maxLevel[HITS] = 50;
                return null;
            });
            int[] start = live.of(name, p -> new int[] {p.x, p.y});
            client.send(153, ByteBuffer.allocate(2).putShort((short) captain).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Hey ugly!"), "the captain's menu");
            client.send(116, (byte) 2);
            long angry = tickOf(live, client, ANGRY);
            long grabbed = grab == null ? 0 : tickOf(live, client, grab);
            long cart = tickOf(live, client, CART);
            int damage = 50 - live.of(name, p -> p.level[HITS]);
            long dumped = tickOf(live, client, DUMPED);
            long desert = tickWhen(live, () -> Boolean.TRUE.equals(live.of(name, p -> Math.abs(p.x - start[0]) + Math.abs(p.y - start[1]) > 10)),
                    "the desert");
            assertEquals(2, dumped - cart, "dumped after the cart");
            assertEquals(2, desert - dumped, "in the desert after the line");
            assertEquals((Object) (count + 1), live.of(name, p -> (Object) p.cache.get(CAPTAIN_PUNISHMENTS)), "the count");
            return new long[] {angry, cart, desert, damage, grabbed};
        }

        /**
         * A player's first insult has the guard pretend to hit it, the first of the three warnings, and counts it: in 4 of 4
         * recordings the warnings come in turn, then the way to the desert (R-73c712cd at 1:20:37.66, 1:22:09.94, 1:23:22.10,
         * the desert at 1:23:50.26; R-9c8c4007, R-aa9380df, R-ded04e82 alike).
         */
        @Test
        void aPlayersFirstInsultHasTheGuardPretendToHitIt(@TempDir Path dir) throws Exception {
            String name = "first";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int captain = beside(live, name, MERCENARY_CAPTAIN, 91, 803, 0);
                client.send(153, ByteBuffer.allocate(2).putShort((short) captain).array());
                ContentLiveWorld.waitFor(() -> client.text().contains("Hey ugly!"), "the captain's menu");
                client.send(116, (byte) 2);
                tickOf(live, client, "A guard approaches you and pretends to start hiting you.");
                assertEquals((Object) 1, live.of(name, p -> (Object) p.cache.get(CAPTAIN_PUNISHMENTS)), "the count");
                assertFalse(client.text().contains(ANGRY), "no way to the desert");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }

        /**
         * The first way to the desert, "Guard: Ok, that does it!" and "this person", the grab's line 14 ticks after the
         * sword's, the cart with 4 damage 2 after it (4 of 4: R-73c712cd at 1:23:50.26, R-9c8c4007 at 0:32:47.66,
         * R-aa9380df at 0:11:04.78, R-ded04e82 at 0:48:11.48); without water, the cart's line in the teleport's tick (17 of
         * 17 recorded scenes with none).
         */
        @Test
        void theFirstWayToTheDesertTakesFourHitsAndLeavesAPlayerWithoutWaterAsTheCartGoes(@TempDir Path dir) throws Exception {
            String name = "firstway";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                long[] t = toTheDesert(live, client, name, 3, 0, ROUGH);
                long leaves = tickOf(live, client, CART_LEAVES);
                assertEquals(14, t[4] - t[0], "the grab after the sword");
                assertEquals(16, t[1] - t[0], "the cart after the sword");
                assertEquals(4, t[3], "the damage");
                assertEquals(t[2], leaves, "the cart's line with the player in the desert");
                assertFalse(client.text().contains("You won't be needing that water any more!"), "no water taken");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }

        /**
         * The second, the grab said by the guard, the cart with 5 damage 17 ticks after the sword's line (4 of 4: R-73c712cd
         * at 1:24:51.86, R-9c8c4007 at 0:34:26.64, R-aa9380df at 0:13:23.08, R-ded04e82 at 0:50:14.90).
         */
        @Test
        void theSecondHasTheGuardSayTheGrabAndTakesFiveHits(@TempDir Path dir) throws Exception {
            String name = "secondway";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                long[] t = toTheDesert(live, client, name, 4, 0, null);
                assertEquals(17, t[1] - t[0], "the cart after the sword");
                assertEquals(5, t[3], "the damage");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }

        /**
         * Every later one beats the player, 5 or 6 damage 16 ticks after the sword's line and the cart 2 after that (12 of 12:
         * R-148528bf at 0:01:13.38, R-73c712cd at 1:26:57.38 and 2 more, R-9c8c4007 at 0:35:53.32 and 1 more, R-aa9380df at
         * 0:14:22.58, R-ded04e82 at 0:51:42.64 and 4 more), and the water is taken in the desert, as the 3 scenes of a player
         * holding water show (R-148528bf at 0:01:27.34, server packets 419 to 440; R-ded04e82 at 0:48:24.00 and 0:50:28.04):
         * every water skin with water in it, one empty skin given back, a guard saying so in the teleport's tick, the water
         * thrown 5 ticks on and the cart 2 after.
         */
        @Test
        void laterOnesBeatThePlayerAndTheWaterIsTakenInTheDesert(@TempDir Path dir) throws Exception {
            String name = "laterway";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                long[] t = toTheDesert(live, client, name, 5, 2, BEAT);
                assertEquals(14, t[4] - t[0], "the beating after the sword");
                assertEquals(18, t[1] - t[0], "the cart after the sword");
                assertTrue(t[3] == 5 || t[3] == 6, "the damage, 5 or 6: " + t[3]);
                int[] skins = live.of(name, p -> {
                    int[] n = new int[2];
                    for (var i : p.inventory) {
                        n[0] += i.id == FULL_WATER_SKIN ? 1 : 0;
                        n[1] += i.id == EMPTY_WATER_SKIN ? 1 : 0;
                    }
                    return n;
                });
                assertEquals(0, skins[0], "the water skins taken");
                assertEquals(1, skins[1], "one empty water skin given back");
                assertEquals(1, guardsAt(live, name), "a guard at the player's tile");
                long thrown = tickOf(live, client, "The guards throw your water away...");
                long cart = tickOf(live, client, CART_LEAVES);
                assertEquals(5, thrown - t[2], "the water thrown after the teleport");
                assertEquals(2, cart - thrown, "the cart after the water");
                live.ticks(1);
                assertEquals(0, guardsAt(live, name), "the guard gone with the cart");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }
    }

    private static int guardsAt(ContentLiveWorld live, String name) throws Exception {
        return live.call(world -> {
            var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
            int n = 0;
            for (var npc : world.npcs) {
                if (npc != null && npc.id == DRAFT_GUARD && Math.abs(npc.x - p.x) <= 2 && Math.abs(npc.y - p.y) <= 2) {
                    n++;
                }
            }
            return n;
        });
    }
}
