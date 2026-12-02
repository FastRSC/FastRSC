package fastrsc.content.plugins.authentic.quests.members.touristtrap;

import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.TOURIST_TRAP;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickAt;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickOf;
import static fastrsc.content.plugins.authentic.quests.members.touristtrap.GuardScene.tickWhen;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Where an attacked guard takes the player is decided by where it stands, as on Jagex's: in the cave, the cave's guards'
 * scene, to the cell at 89,801 from the cave's east end and to 75,3625 from the rest; upstream sends a mercenary's
 * attacker to the desert and a cave guard's to 74,3626 (TouristTrap.java:3031, :3082).
 * A deliberate deviation (design §2, U192).
 * The water taken in the desert is every water skin with water in it, one empty skin given back, a guard at the
 * player's tile saying so, after the teleport; upstream takes a bowl of water only, before it (:543-548).
 * A deliberate deviation (design §2, U190).
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class GuardDestinationsLiveTest {

    private static final int USER = 10;
    /** {@code NpcId.MERCENARY}, {@code NpcId.MERCENARY_ESCAPEGATES}, {@code NpcId.MERCENARY_JAILDOOR}, {@code NpcId.DRAFT_MERCENARY_GUARD}. */
    private static final int MERCENARY = 668;
    private static final int ESCAPE_GATES = 670;
    private static final int JAIL_DOOR = 692;
    private static final int DRAFT_GUARD = 710;
    /** {@code NpcId.ROWDY_GUARD} and {@code NpcId.ROWDY_SLAVE}. */
    private static final int ROWDY_GUARD = 716;
    private static final int ROWDY_SLAVE = 718;
    /** {@code ItemId.FULL_WATER_SKIN}, {@code WATER_SKIN_MOUTHFUL_LEFT} and {@code EMPTY_WATER_SKIN}. */
    private static final int FULL_WATER_SKIN = 1016;
    private static final int MOUTHFUL_LEFT = 1084;
    private static final int EMPTY_WATER_SKIN = 1085;

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
    }

    /** The player, holding no key, beside the first NPC of {@code id} near {@code x},{@code y} at stage 5: its index. */
    private static int beside(ContentLiveWorld live, String name, int id, int x, int y, int stage) throws Exception {
        int[] npc = live.call(world -> {
            // The cave's rowdy guards and slaves pick fights, and a player fighting attacks no one (TouristTrap.java:3002).
            for (var n : world.npcs) {
                if (n != null && (n.id == ROWDY_GUARD || n.id == ROWDY_SLAVE)) {
                    world.unregisterNpc(n);
                }
            }
            for (var n : world.npcs) {
                if (n != null && n.id == id && Math.abs(n.x - x) <= 6 && Math.abs(n.y - y) <= 6) {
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

    /** The attack, its menu answered: the tick of "You decide to attack the guard.". */
    private static long attack(ContentLiveWorld live, ContentLiveWorld.Client client, int guard) throws Exception {
        client.send(190, ByteBuffer.allocate(2).putShort((short) guard).array());
        ContentLiveWorld.waitFor(() -> client.text().contains("Yes, I want to attack him."), "the attack's menu");
        client.send(116, (byte) 0);
        return tickOf(live, client, "You decide to attack the guard.");
    }

    /** The cave's guards' scene from the attack, no key held: their help at 3, the beating at 5, the cell at 12. */
    private static void toTheCell(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int guard, int x, int y)
            throws Exception {
        long decide = attack(live, client, guard);
        long help = tickOf(live, client, "Some guards rush to help their comrade.");
        long beaten = tickOf(live, client, "You are roughed up a bit by the guards");
        long cell = tickAt(live, name, x, y);
        assertEquals(3, help - decide, "the guards' help");
        assertEquals(2, beaten - help, "the beating after the help");
        assertEquals(9, cell - help, "the cell after the help");
        assertFalse(live.log().contains("plugin threw"), live.log());
    }

    @Test
    void aMercenaryAttackedInTheCaveSendsThePlayerToTheCavesCell(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir, "cavemerc"); ContentLiveWorld.Client client = live.logIn("cavemerc")) {
            toTheCell(live, client, "cavemerc", beside(live, "cavemerc", MERCENARY, 69, 3606, 5), 75, 3625);
        }
    }

    @Test
    void theGuardAtTheCavesEastEndSendsThePlayerToTheCampsCell(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir, "eastend"); ContentLiveWorld.Client client = live.logIn("eastend")) {
            toTheCell(live, client, "eastend", beside(live, "eastend", ESCAPE_GATES, 83, 3640, 5), 89, 801);
        }
    }

    @Test
    void theJailDoorsGuardSendsThePlayerToTheCavesCellAtJagexsTile(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir, "jaildoor"); ContentLiveWorld.Client client = live.logIn("jaildoor")) {
            toTheCell(live, client, "jaildoor", beside(live, "jaildoor", JAIL_DOOR, 70, 3626, 5), 75, 3625);
        }
    }

    @Test
    void theGuardsTakeTheWaterSkinsInTheDesert(@TempDir Path dir) throws Exception {
        String name = "thirsty";
        try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
            int guard = beside(live, name, MERCENARY, 94, 807, 0);
            live.of(name, p -> {
                p.inventory.add(new Item(FULL_WATER_SKIN, 1, false, false));
                p.inventory.add(new Item(FULL_WATER_SKIN, 1, false, false));
                p.inventory.add(new Item(MOUTHFUL_LEFT, 1, false, false));
                return null;
            });
            int[] start = live.of(name, p -> new int[] {p.x, p.y});
            client.send(153, ByteBuffer.allocate(2).putShort((short) guard).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("What are you guarding?"), "the guard's menu");
            client.send(116, (byte) 0);
            ContentLiveWorld.waitFor(() -> client.text().contains("Perhaps five gold coins will make it my business?"), "the coins' menu");
            client.send(116, (byte) 0);
            long desert = tickWhen(live, () -> Boolean.TRUE.equals(live.of(name, p -> Math.abs(p.x - start[0]) + Math.abs(p.y - start[1]) > 10)),
                    "the desert");
            int[] skins = live.of(name, p -> {
                int[] n = new int[3];
                for (var i : p.inventory) {
                    n[0] += i.id == FULL_WATER_SKIN ? 1 : 0;
                    n[1] += i.id == MOUTHFUL_LEFT ? 1 : 0;
                    n[2] += i.id == EMPTY_WATER_SKIN ? 1 : 0;
                }
                return n;
            });
            assertEquals(0, skins[0] + skins[1], "the water skins taken");
            assertEquals(1, skins[2], "one empty water skin given back");
            assertEquals(1, guardsAt(live, name), "a guard at the player's tile");
            long thrown = tickOf(live, client, "The guards throw your water away...");
            long cart = tickOf(live, client, "The guards move off in the cart leaving you stranded in the desert.");
            assertEquals(5, thrown - desert, "the water thrown after the teleport");
            assertEquals(2, cart - thrown, "the cart after the water");
            live.ticks(1);
            assertEquals(0, guardsAt(live, name), "the guard gone with the cart");
            assertFalse(live.log().contains("plugin threw"), live.log());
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
