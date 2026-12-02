package fastrsc.content.plugins.authentic.itemactions;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import fastrsc.world.defs.SpellDef;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A plugin an item started first runs after the rest of the tick's packets and after the plugins queued before it
 * (PlayerTick.java:106-137, upstream Player.java:2413-2423), and the player is busy only from that run
 * (ScriptContext.java:397-409). An item taken in between, by a spell cast on it or by a drop sent first, is gone when
 * the plugin runs, and a plugin that takes its trigger's item without looking makes its product from nothing: the cape
 * dye takes the cape, ignores the answer and gives the dyed cape (InvUseOnItem.java:297-305). Here the plugin does not
 * start when its trigger's item is no longer held, a deliberate deviation (design §2, U178). On a live Uranium world over
 * sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class SameTickTakenItemLiveTest {

    private static final int COINS = 10;
    private static final int RED_CAPE = 183;
    private static final int BLACK_CAPE = 209;
    private static final int REDDYE = 238;
    private static final int BONES = 20;
    private static final int YELLOWGREEN_CLAY = 1500;

    /** The inventory's amounts by item id. */
    private static Map<Integer, Integer> held(ContentLiveWorld live) throws Exception {
        return live.of("dyer", p -> {
            Map<Integer, Integer> out = new TreeMap<>();
            for (fastrsc.server.model.player.Item i : p.inventory) {
                out.merge(i.id, i.amount, Integer::sum);
            }
            return out;
        });
    }

    private static ContentLiveWorld boot(Path dir) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("dyer", 10, 120, 648));
    }

    /** The pack: the black cape in slot 0, {@code second} in slot 1, then {@code more}. */
    private static void pack(ContentLiveWorld live, int second, List<SpellDef.RuneCost> more) throws Exception {
        live.of("dyer", p -> {
            p.inventory.clear();
            p.inventory.add(new fastrsc.server.model.player.Item(BLACK_CAPE, 1, false, false));
            p.inventory.add(new fastrsc.server.model.player.Item(second, 1, false, false));
            for (SpellDef.RuneCost r : more) {
                p.inventory.add(new fastrsc.server.model.player.Item(r.rune(), r.count(), false, false));
            }
            return null;
        });
    }

    /** The cape (slot 0) used on the dye (slot 1). */
    private static byte[] dye() {
        return ByteBuffer.allocate(4).putShort((short) 0).putShort((short) 1).array();
    }

    /**
     * No plugin takes a cape used on bones, so the default answers (Default.java:182-184), whatever the cape has
     * become: alched in the same tick, as upstream's runs.
     */
    @Test
    void theDefaultAnswersAUseOfAnItemAlchedInTheSameTick(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("dyer")) {
            int[] alchemy = new int[1];
            List<SpellDef.RuneCost> runes = live.call(world -> {
                List<SpellDef> spells = world.image.definitions().spells();
                for (int i = 0; i < spells.size(); i++) {
                    if (spells.get(i).name().equalsIgnoreCase("High level alchemy")) {
                        alchemy[0] = i;
                        var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("dyer"));
                        int magic = world.skills.index("Magic");
                        p.level[magic] = 60;
                        p.maxLevel[magic] = 60;
                        return spells.get(i).requiredRunes();
                    }
                }
                throw new AssertionError("no High level alchemy");
            });
            pack(live, BONES, runes);
            live.ticks(3);
            client.send(91, dye());
            client.send(4, ByteBuffer.allocate(4).putShort((short) alchemy[0]).putShort((short) 0).array());
            ContentLiveWorld.waitFor(() -> held(live).containsKey(COINS), "the alchemy's coins");
            ContentLiveWorld.waitFor(() -> client.text().contains("Nothing interesting happens"), "the default's line");
        }
    }

    @Test
    void aCapeAlchedInTheTickItIsUsedOnTheDyeIsNotAlsoDyed(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("dyer")) {
            int[] alchemy = new int[1];
            List<SpellDef.RuneCost> runes = live.call(world -> {
                List<SpellDef> spells = world.image.definitions().spells();
                for (int i = 0; i < spells.size(); i++) {
                    if (spells.get(i).name().equalsIgnoreCase("High level alchemy")) {
                        alchemy[0] = i;
                        var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("dyer"));
                        int magic = world.skills.index("Magic");
                        p.level[magic] = 60;
                        p.maxLevel[magic] = 60;
                        return spells.get(i).requiredRunes();
                    }
                }
                throw new AssertionError("no High level alchemy");
            });
            pack(live, REDDYE, runes);
            live.ticks(3);
            // One tick: the dye's plugin is queued, then the cape is alched while the packets are handled.
            client.sendTogether(ContentLiveWorld.frame(91, dye()),
                    ContentLiveWorld.frame(4, ByteBuffer.allocate(4).putShort((short) alchemy[0]).putShort((short) 0).array()));
            ContentLiveWorld.waitFor(() -> held(live).containsKey(COINS), "the alchemy's coins");
            live.ticks(3);
            Map<Integer, Integer> held = held(live);
            assertEquals(null, held.get(RED_CAPE), "no red cape: the one cape was alched " + held);
            assertEquals(1, held.get(REDDYE), "the dye kept " + held);
        }
    }

    /**
     * An option asked for several of an item names a copy at that amount, which no container holds
     * (ItemActionHandler.java:61): the plugin runs as upstream's, burying one bone where nothing batches.
     */
    @Test
    void anOptionForSeveralOfAnItemStillRuns(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("dyer")) {
            live.of("dyer", p -> {
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(BONES, 1, false, false));
                p.inventory.add(new fastrsc.server.model.player.Item(BONES, 1, false, false));
                return null;
            });
            live.ticks(3);
            client.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(2).put((byte) 0).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("You bury the bones"), "the burial");
            live.ticks(2);
            assertEquals(1, held(live).get(BONES), "one bone buried " + held(live));
        }
    }

    /**
     * An option asked for several is handed an item content made at that amount, which a removal finds by its id
     * (ItemActionHandler.java:61, CarriedItems.java:98-112): two yellowgreen clays shaped by one option asked for two are
     * both taken (YellowgreenClay.java:15-19).
     */
    @Test
    void anOptionForSeveralTakesThemByTheirId(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("dyer")) {
            live.call(world -> {
                var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("dyer"));
                int crafting = world.skills.index("Crafting");
                p.level[crafting] = 10;
                p.maxLevel[crafting] = 10;
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(YELLOWGREEN_CLAY, 1, false, false));
                p.inventory.add(new fastrsc.server.model.player.Item(YELLOWGREEN_CLAY, 1, false, false));
                return null;
            });
            live.ticks(3);
            client.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(2).put((byte) 0).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Would you like to shape the clay?"), "the menu");
            client.send(116, (byte) 0);
            // Uranium's restrict_item_id refuses the ears, a custom item (Inventory.java:104-109); the removal is the point.
            ContentLiveWorld.waitFor(() -> client.text().contains("You sculpt the clay"), "the sculpture");
            assertEquals(null, held(live).get(YELLOWGREEN_CLAY), "both clays taken " + held(live));
        }
    }

    @Test
    void aCapeDroppedInTheTickItIsUsedOnTheDyeIsNotAlsoDyed(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = boot(dir); ContentLiveWorld.Client client = live.logIn("dyer")) {
            pack(live, REDDYE, List.of());
            live.ticks(3);
            // One tick: the drop's plugin is queued first, then the dye's; the drop runs first.
            client.sendTogether(ContentLiveWorld.frame(246, ByteBuffer.allocate(4).putShort((short) 0).putShort((short) 0).array()),
                    ContentLiveWorld.frame(91, dye()));
            ContentLiveWorld.waitFor(() -> !held(live).containsKey(BLACK_CAPE), "the cape dropped");
            live.ticks(3);
            Map<Integer, Integer> held = held(live);
            assertEquals(null, held.get(RED_CAPE), "no red cape: the one cape was dropped " + held);
            assertEquals(1, held.get(REDDYE), "the dye kept " + held);
            int onTheGround = live.call(world -> {
                int[] n = new int[1];
                world.ground.forEachTile((tile, items) -> {
                    for (var g : items) {
                        if (g.id == BLACK_CAPE) {
                            n[0]++;
                        }
                    }
                });
                return n[0];
            });
            assertEquals(1, onTheGround, "the cape on the ground");
        }
    }
}
