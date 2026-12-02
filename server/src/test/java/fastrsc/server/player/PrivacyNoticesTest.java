package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Notice;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Proxy;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The private-message block's notice to every world: the first change in a tick at once, the setting as it then stands
 * at the player's message pass if it changed again: a deliberate deviation (design §2, D-privacy-notices). Upstream
 * tells every change (PlayerSettings.java:56-62), one a packet. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class PrivacyNoticesTest {

    private record Wired(GameWorld world, WorldEntry entry, Friends friends, int[] told) {}

    private static Wired wired() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        Friends friends = new PlayerTick(world, settings, entry, i -> null, p -> true, p -> {}).packets().friends();
        LocalBackbone local = new LocalBackbone(List.of(), h -> null);
        int[] told = {0};
        Backbone counting = (Backbone) Proxy.newProxyInstance(Backbone.class.getClassLoader(), new Class<?>[] {Backbone.class},
                (proxy, method, args) -> {
                    if (method.getName().equals("publish") && args != null && args[0] instanceof Notice.PrivateBlockChanged) {
                        told[0]++;
                    }
                    try {
                        return method.invoke(local, args);
                    } catch (InvocationTargetException e) {
                        throw e.getCause();
                    }
                });
        local.receiver(friends);
        friends.wire(counting, List::of, false);
        entry.friends = friends;
        return new Wired(world, entry, friends, told);
    }

    @Test
    void a_flood_of_changes_in_a_tick_is_told_at_most_twice() throws Exception {
        Wired w = wired();
        Player p = TestWorld.player(w.world(), "toggler", 1, 120, 648);
        for (int i = 0; i < 60; i++) {
            w.entry().setPrivacySetting(p, 1, i % 2 == 0 ? 1 : 0);
        }
        assertEquals(1, w.told()[0], "the first at once");
        w.friends().processMessageQueue(p);
        assertEquals(2, w.told()[0], "the setting it ends the tick with, which is not the one told");
        w.friends().processMessageQueue(p);
        assertEquals(2, w.told()[0]);

        // Changed and changed back within a tick: the one told stands.
        w.world().advanceTick();
        w.entry().setPrivacySetting(p, 1, 2);
        w.entry().setPrivacySetting(p, 1, 0);
        w.entry().setPrivacySetting(p, 1, 2);
        w.friends().processMessageQueue(p);
        assertEquals(3, w.told()[0]);
    }

    /** A change a tick is told as upstream's, each at once. */
    @Test
    void one_change_a_tick_is_told_at_once() throws Exception {
        Wired w = wired();
        Player p = TestWorld.player(w.world(), "toggler", 1, 120, 648);
        for (int i = 0; i < 5; i++) {
            w.entry().setPrivacySetting(p, 1, i % 2 == 0 ? 1 : 0);
            assertEquals(i + 1, w.told()[0]);
            w.friends().processMessageQueue(p);
            w.world().advanceTick();
        }
    }
}
