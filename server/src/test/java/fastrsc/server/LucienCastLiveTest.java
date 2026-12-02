package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.SpellDef;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A combat spell at Lucien Edge with Temple of Ikov unfinished and no Pendant of Armadyl worn is refused as Jagex's
 * server refuses it, a deliberate deviation (design §2, U175): his two lines three ticks apart, then "You decide you
 * don't want to attack Lucien really" three ticks on and "He is your friend" two after that, the caster busy until the
 * last; no rune spent, and the caster stays. Upstream's {@code mes} on the packet's handler, which has no plugin task
 * there, throws (SpellHandler.java:592-599, Functions.java:196-197, PluginTask.java:28-30), and the caster is asked to
 * leave once any fight ends (PayloadProcessorManager.java:166-168). On a live Uranium world over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class LucienCastLiveTest {

    private static final int LUCIEN_EDGE = 364;
    /** The custom client's {@code CAST_ON_NPC}: the spell, then the NPC's index (PayloadCustomParser.java:697-701). */
    private static final int CAST_ON_NPC = 50;

    private static final List<String> LINES = List.of("I'm sure you don't want to attack me really", "I am your friend",
            "You decide you don't want to attack Lucien really", "He is your friend");

    @Test
    void aStrikeAtLucienWithoutThePendantIsRefusedAndTheCasterStays(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("caster", 10, 120, 648));
                LiveWorld.Client client = live.logIn("caster")) {
            live.ticks(2);
            int[] spellNpcRunes = live.call(() -> {
                GameWorld world = live.server.world();
                List<SpellDef> spells = world.image.definitions().spells();
                int index = -1;
                for (int i = 0; i < spells.size(); i++) {
                    if (spells.get(i).name().equalsIgnoreCase("Wind strike")) {
                        index = i;
                    }
                }
                Player p = live.server.online("caster");
                int magic = world.skills.index("Magic");
                p.level[magic] = 99;
                p.maxLevel[magic] = 99;
                for (SpellDef.RuneCost r : spells.get(index).requiredRunes()) {
                    p.inventory.add(new Item(r.rune(), r.count(), false, false));
                }
                Npc lucien = DragonBreathLiveTest.besideNpc(world, p, LUCIEN_EDGE);
                return new int[] {index, lucien.index, runes(p)};
            });
            assertTrue(spellNpcRunes[0] >= 0, "Wind Strike");
            live.ticks(2);
            client.send(CAST_ON_NPC, ByteBuffer.allocate(4).putShort((short) spellNpcRunes[0]).putShort((short) spellNpcRunes[1]).array());
            long first = tickOf(live, client, LINES.get(0));
            boolean busy = live.of("caster", p -> p.busy);
            assertTrue(busy, "busy during the refusal");
            long second = tickOf(live, client, LINES.get(1));
            long third = tickOf(live, client, LINES.get(2));
            long fourth = tickOf(live, client, LINES.get(3));
            assertEquals(List.of(3L, 3L, 2L), List.of(second - first, third - second, fourth - third), "the lines' spacing in ticks");
            String text = client.text();
            for (int i = 1; i < LINES.size(); i++) {
                assertTrue(text.indexOf(LINES.get(i - 1)) < text.indexOf(LINES.get(i)), "in order: " + LINES.get(i));
            }
            live.ticks(2);
            boolean free = !live.of("caster", p -> p.busy);
            assertTrue(free, "free after the last line");
            assertNotNull(live.online("caster"), "still in the world");
            assertFalse(client.closed(), "the connection open");
            int runes = live.of("caster", LucienCastLiveTest::runes);
            assertEquals(spellNpcRunes[2], runes, "no rune spent");
        }
    }

    private static int runes(Player p) {
        int n = 0;
        for (Item i : p.inventory) {
            n += i.amount;
        }
        return n;
    }

    /** The tick the line came in: the world's tick read on the game thread, between ticks, once the client has it. */
    private static long tickOf(LiveWorld live, LiveWorld.Client client, String line) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!client.text().contains(line)) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + line);
            Thread.sleep(5);
        }
        return live.tick();
    }
}
