package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The free quests' messages wait as Jagex's did, site by site, a deliberate deviation (design §2, U216): Traiborn's bones
 * a line, 4 ticks, then the bone (upstream the bone, the line, a tick: DemonSlayer.java:367-370); the cook's hand-in 5
 * (upstream 3: CooksAssistant.java:87); the piranhas 7 and 8 with the fish food taken at once (upstream 3 and 3, the food
 * last: ErnestTheChicken.java:81-87); Sir Prysin 5 and 5, Silverlight given in the tick the keys are taken (upstream 3,
 * 3, 3, the keys first: DemonSlayer.java:706-715); the Shield of Arrav book 4 after each long line (upstream 3:
 * ShieldOfArrav.java:483-510). On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class QuestMessageWaitsLiveTest {

    private static final int USER = 10;
    /** {@code NpcId.TRAIBORN_THE_WIZARD}, {@code NpcId.COOK}, {@code NpcId.SIR_PRYSIN}. */
    private static final int TRAIBORN = 17;
    private static final int COOK = 7;
    private static final int SIR_PRYSIN = 16;
    /** {@code ErnestTheChicken.QuestObjects.FOUNTAIN}. */
    private static final int FOUNTAIN = 86;
    private static final int BONES = 20;
    private static final int EGG = 19;
    private static final int POT_OF_FLOUR = 136;
    private static final int MILK = 22;
    private static final int POISONED_FISH_FOOD = 178;
    private static final int SILVERLIGHT_KEY_1 = 25;
    private static final int SILVERLIGHT_KEY_2 = 26;
    private static final int SILVERLIGHT_KEY_3 = 51;
    private static final int SILVERLIGHT = 52;
    private static final int BOOK = 30;
    /** {@code Quests.COOKS_ASSISTANT}, {@code Quests.DEMON_SLAYER}. */
    private static final int COOKS_ASSISTANT = 1;
    private static final int DEMON_SLAYER = 2;

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, USER, 120, 648));
    }

    private static void holding(ContentLiveWorld live, String name, int stage, int quest, int... items) throws Exception {
        live.of(name, p -> {
            p.setQuestStage(quest, stage);
            p.inventory.clear();
            for (int id : items) {
                p.inventory.add(new Item(id, 1, false, false));
            }
            return null;
        });
    }

    private static int count(ContentLiveWorld live, String name, int id) throws Exception {
        return live.of(name, p -> (int) p.inventory.stream().filter(i -> i.id == id).count());
    }

    private static void talkTo(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int npcId) throws Exception {
        int[] npc = live.besideNpc(name, npcId);
        assertNotNull(npc, "npc " + npcId + " with a free tile beside it");
        live.ticks(3);
        client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
    }

    private static int occurrences(String text, String of) {
        int n = 0;
        for (int at = text.indexOf(of); at >= 0; at = text.indexOf(of, at + 1)) {
            n++;
        }
        return n;
    }

    /** The tick in which the {@code n}th {@code text} reaches the client, polled between ticks. */
    private static long tickOf(ContentLiveWorld live, ContentLiveWorld.Client client, String text, int n) throws Exception {
        long deadline = System.nanoTime() + 60_000_000_000L;
        while (occurrences(client.text(), text) < n) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + text + " #" + n);
            Thread.sleep(5);
        }
        return live.call(GameWorld::tick);
    }

    private static long tickOf(ContentLiveWorld live, ContentLiveWorld.Client client, String text) throws Exception {
        return tickOf(live, client, text, 1);
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Traiborn {

        @Test
        void eachBoneIsTakenFourTicksAfterItsLine(@TempDir Path dir) throws Exception {
            String name = "boner";
            String line = "You give Traiborn a set of bones";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                holding(live, name, 3, DEMON_SLAYER, BONES, BONES, BONES);
                talkTo(live, client, name, TRAIBORN);
                long first = tickOf(live, client, line, 1);
                assertEquals(3, count(live, name, BONES), "the first bone still held at its line");
                long second = tickOf(live, client, line, 2);
                assertEquals(2, count(live, name, BONES), "the first bone taken with the second line");
                long third = tickOf(live, client, line, 3);
                long done = tickOf(live, client, "That's all of them");
                assertEquals(4, second - first, "the second line");
                assertEquals(4, third - second, "the third line");
                assertEquals(4, done - third, "the last bone and the player's line");
                assertEquals(0, count(live, name, BONES), "the three taken");
                assertEquals(3, live.<Integer>of(name, p -> p.cacheInt("traiborn_bones", -1)), "three counted");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Cook {

        @Test
        void theHandInCompletesFiveTicksAfterItsLine(@TempDir Path dir) throws Exception {
            String name = "baker";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                holding(live, name, 1, COOKS_ASSISTANT, EGG, POT_OF_FLOUR, MILK);
                talkTo(live, client, name, COOK);
                long given = tickOf(live, client, "You give some milk, an egg and some flour to the cook");
                long done = tickOf(live, client, "You have completed the cook's assistant quest");
                assertEquals(5, done - given, "the completion");
                assertEquals(0, count(live, name, MILK), "the milk taken");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Fountain {

        @Test
        void thePiranhasEatSevenTicksOnAndDieEightAfter(@TempDir Path dir) throws Exception {
            String name = "angler";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int[] at = live.call(world -> {
                    for (SceneryLoc o : world.image.spawns().scenery()) {
                        if (o.id() == FOUNTAIN) {
                            return new int[] {o.x(), o.y()};
                        }
                    }
                    return null;
                });
                assertNotNull(at, "the fountain");
                assertNotNull(live.besideTile(name, at[0], at[1]), "a free tile beside the fountain");
                holding(live, name, 1, 6, POISONED_FISH_FOOD);
                live.ticks(3);
                client.send(115, ByteBuffer.allocate(6).putShort((short) at[0]).putShort((short) at[1]).putShort((short) 0).array());
                long poured = tickOf(live, client, "You pour the poisoned fish food into the fountain");
                assertEquals(0, count(live, name, POISONED_FISH_FOOD), "the food taken with the line");
                long eating = tickOf(live, client, "You see the pirhanas eating the food");
                long dead = tickOf(live, client, "The pirhanas drop dead and float to the surface");
                assertEquals(7, eating - poured, "the eating");
                assertEquals(8, dead - eating, "the deaths");
                ContentLiveWorld.waitFor(() -> live.<Boolean>of(name, p -> p.cache.containsKey("poisoned_fountain")), "the fountain poisoned");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Prysin {

        @Test
        void silverlightIsGivenTenTicksOnAsTheKeysAreTaken(@TempDir Path dir) throws Exception {
            String name = "knight";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                holding(live, name, 3, DEMON_SLAYER, SILVERLIGHT_KEY_1, SILVERLIGHT_KEY_2, SILVERLIGHT_KEY_3);
                talkTo(live, client, name, SIR_PRYSIN);
                long keys = tickOf(live, client, "You give all three keys to Sir Prysin");
                assertEquals(1, count(live, name, SILVERLIGHT_KEY_1), "the keys held through the waits");
                long box = tickOf(live, client, "Sir Prysin unlocks a long thin box");
                assertEquals(1, count(live, name, SILVERLIGHT_KEY_3), "the keys held at the box");
                long sword = tickOf(live, client, "Prysin hands you an impressive looking sword");
                assertEquals(5, box - keys, "the box");
                assertEquals(5, sword - box, "the sword");
                ContentLiveWorld.waitFor(() -> count(live, name, SILVERLIGHT) == 1, "Silverlight given");
                assertEquals(0, count(live, name, SILVERLIGHT_KEY_1) + count(live, name, SILVERLIGHT_KEY_2)
                    + count(live, name, SILVERLIGHT_KEY_3), "the keys taken");
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class ArravBook {

        @Test
        void theBookWaitsFourAfterALongLine(@TempDir Path dir) throws Exception {
            String name = "reader";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                holding(live, name, 0, 12, BOOK);
                live.ticks(3);
                client.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array());
                long by = tickOf(live, client, "By A.R.Wright");
                long arrav = tickOf(live, client, "Arrav is probably the best known hero of the 4th age.");
                long one = tickOf(live, client, "One surviving artifact from the 4th age is a fabulous shield.");
                long however = tickOf(live, client, "However in the year 143 of the 5th age");
                long gang = tickOf(live, client, "A gang of thieves called the phoenix gang broke into the museum");
                assertEquals(3, arrav - by, "after a short line");
                assertEquals(4, one - arrav, "after a long line");
                assertEquals(3, gang - however, "after a short line");
                assertFalse(live.log().contains("plugin threw"), live.log());
            }
        }
    }
}
