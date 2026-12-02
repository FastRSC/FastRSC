package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.Npc;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Possession and Lain, deliberate deviations (design §2, U117, U118, U119). A second possession's event replaces the first one's,
 * which stops after the tick it is superseded in, where upstream's runs on beside it (Mob.java:486, :524; U117). A Lain that stops itself, alone in the world, is
 * cleared, so its player is lain no more; upstream's stays set (Mob.java:559, :1016-1018; U118), and {@code ::reset}
 * forgets it (Event.java:634). {@code ::weird} of a Lain possessing an NPC ends after the reset; upstream casts the NPC
 * to a player (Event.java:654; U119). On a live Uranium world with its content over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class PossessionLiveTest {

    private static final int ADMIN = 1;
    private static final String POSSESSION = "Moderator possessing Mob";

    @Test
    void aSecondPossessionRetiresTheFirstsEvent(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("spirit", ADMIN, 120, 648),
                new ContentLiveWorld.Character("host", 10, 122, 648));
                ContentLiveWorld.Client spirit = live.logIn("spirit");
                ContentLiveWorld.Client _ = live.logIn("host")) {
            live.ticks(2);
            spirit.command("possess host");
            live.ticks(2);
            spirit.command("possess host");
            live.ticks(3);
            long running = live.call(world -> world.events.tracked().stream()
                    .filter(e -> e instanceof GameTickEvent g && POSSESSION.equals(g.getDescriptor()) && e.running()).count());
            assertEquals(1, running, "possession events running");
        }
    }

    @Test
    void aLainAloneIsLainNoMore(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("lain", ADMIN, 120, 648));
                ContentLiveWorld.Client lain = live.logIn("lain")) {
            live.ticks(2);
            lain.command("lain");
            ContentLiveWorld.waitFor(() -> lain.text().contains("You are alone and disconnected, lain."), "Lain alone");
            live.ticks(2);
            lain.command("reset");
            ContentLiveWorld.waitFor(() -> lain.text().contains("A shiny crystal that lets you reset things."), "a reset crystal, not a Lain forgotten");
            assertFalse(lain.text().contains("You are forgotten."));
        }
    }

    @Test
    void weirdOfALainPossessingAnNpcEnds(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("lain", ADMIN, 120, 648),
                new ContentLiveWorld.Character("host", 10, 122, 648));
                ContentLiveWorld.Client lain = live.logIn("lain");
                ContentLiveWorld.Client _ = live.logIn("host")) {
            live.ticks(2);
            lain.command("lain 1000");
            live.ticks(3);
            Integer npc = live.call(world -> {
                for (Npc n : world.npcs) {
                    if (n != null) {
                        return n.index;
                    }
                }
                return null;
            });
            assertNotNull(npc, "an NPC");
            lain.command("pnpc " + npc);
            ContentLiveWorld.waitFor(() -> lain.text().contains("Your spirit has entered"), "the NPC possessed");
            live.ticks(2);
            lain.command("weird");
            live.ticks(3);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
            boolean lainSet = live.of("lain", p -> p.lainEvent != null);
            assertFalse(lainSet, "the Lain reset");
        }
    }
}
