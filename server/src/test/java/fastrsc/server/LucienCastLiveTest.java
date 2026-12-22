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
 * last; no rune spent, and the caster stays. On a Uranium world stepped tick by tick, over a socket; needs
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
        try (SteppedWorld w = SteppedWorld.boot(dir, 1, Map.of(), List.of(new SteppedWorld.Character("caster", 120, 648)))) {
            w.login("caster", false);
            w.stepUntil(() -> w.server.online("caster") != null, 50, "logged in");
            w.step();
            w.step();
            int[] spellNpcRunes = w.call(() -> {
                GameWorld world = w.server.world();
                List<SpellDef> spells = world.image.definitions().spells();
                int index = -1;
                for (int i = 0; i < spells.size(); i++) {
                    if (spells.get(i).name().equalsIgnoreCase("Wind strike")) {
                        index = i;
                    }
                }
                Player p = w.server.online("caster");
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
            w.step();
            w.step();
            w.send("caster", 0, new byte[0], CAST_ON_NPC,
                    ByteBuffer.allocate(4).putShort((short) spellNpcRunes[0]).putShort((short) spellNpcRunes[1]).array());
            long first = w.stepUntil(() -> w.text("caster").contains(LINES.get(0)), 20, LINES.get(0));
            assertTrue(w.call(() -> w.server.online("caster").busy), "busy during the refusal");
            long second = w.stepUntil(() -> w.text("caster").contains(LINES.get(1)), 20, LINES.get(1));
            long third = w.stepUntil(() -> w.text("caster").contains(LINES.get(2)), 20, LINES.get(2));
            long fourth = w.stepUntil(() -> w.text("caster").contains(LINES.get(3)), 20, LINES.get(3));
            assertEquals(List.of(3L, 3L, 2L), List.of(second - first, third - second, fourth - third), "the lines' spacing in ticks");
            String text = w.text("caster");
            for (int i = 1; i < LINES.size(); i++) {
                assertTrue(text.indexOf(LINES.get(i - 1)) < text.indexOf(LINES.get(i)), "in order: " + LINES.get(i));
            }
            w.step();
            w.step();
            assertTrue(w.call(() -> !w.server.online("caster").busy), "free after the last line");
            assertNotNull(w.call(() -> w.server.online("caster")), "still in the world");
            assertFalse(((SteppedWorld.SocketClient) w.client("caster")).closedWithin(0), "the connection open");
            int runes = w.call(() -> runes(w.server.online("caster")));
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
}
