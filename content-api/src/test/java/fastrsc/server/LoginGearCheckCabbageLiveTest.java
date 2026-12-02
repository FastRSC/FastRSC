package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Item;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The login's gear check on a live Cabbage world ({@code Player.checkEquipment2}, Player.java:1047-1115): what the max
 * levels no longer meet is told of and taken off. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class LoginGearCheckCabbageLiveTest {

    private static final int USER = 10;
    /** {@code ItemId.BATTLESTAFF}: magic 30 and attack 30 to wield (Equipment.java:634-645), magic 30 and agility 30 at login (Player.java:1064-1077). */
    private static final int BATTLESTAFF = 614;
    private static final int ATTACK = 0;
    private static final int MAGIC = 6;
    /** {@code ItemId.COOKEDMEAT}. */
    private static final int COOKEDMEAT = 132;

    /**
     * A battlestaff worn with attack and magic 40 and agility 1 passes the wield check and fails the login's on a world with the
     * equipment tab: the player is told twice and the staff goes to the inventory (Player.java:1088-1104).
     */
    @Test
    void aBattlestaffWornBelowItsAgilityIsTakenOffAtTheNextLogin(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("wielder", USER, 120, 648))) {
            try (ContentLiveWorld.Client client = live.logIn("wielder")) {
                live.of("wielder", p -> {
                    for (int skill : new int[] {ATTACK, MAGIC}) {
                        p.xp[skill] = SkillTable.experienceForLevel(40);
                        p.maxLevel[skill] = 40;
                        p.level[skill] = 40;
                    }
                    p.equipment[4] = new Item(BATTLESTAFF, 1, false, true);
                    return true;
                });
                live.ticks(2);
                // A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken.
                for (int i = 0; i < 20 && live.of("wielder", p -> p) != null; i++) {
                    client.send(102);
                    live.ticks(3);
                }
                assertTrue(live.of("wielder", p -> p) == null, "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (ContentLiveWorld.Client again = live.logIn("wielder")) {
                live.ticks(3);
                assertNull(live.of("wielder", p -> p.equipment[4]), "the staff is off");
                long inPack = live.of("wielder", p -> p.inventory.stream().filter(i -> i.id == BATTLESTAFF && !i.wielded).count());
                assertEquals(1L, inPack, "the staff is in the inventory");
                String sent = again.text();
                assertEquals(1, count(sent, "You are not a high enough level to use this item"), "told once of the level");
                assertEquals(1, count(sent.toLowerCase(java.util.Locale.ROOT), "you need to have a agility level of 30"), "told the level");
                assertTrue(sent.indexOf("You are not a high enough level") < sent.toLowerCase(java.util.Locale.ROOT).indexOf("you need to have a agility"));
            }
            String log = live.log();
            assertTrue(!log.contains("exception in server tick"), log);
            assertTrue(!log.contains("Exception during the login"), log);
            assertTrue(!log.contains("NOT BUILT, contained: "), log);
        }
    }

    /**
     * The same staff with the inventory and the bank both full: the player is told of the level, then that neither has
     * room (Equipment.java:210-213, :236-239), and the check's last branch runs the drop trigger with no inventory slot
     * (Player.java:1105-1111). Upstream's default drop unboxes that null slot and throws (Default.java:148-154), so the
     * staff stays worn; here it is dropped as a worn item's drop goes (DropObject.java:60-77), under the player and
     * its own, a deliberate deviation (design §2, U167).
     */
    @Test
    void aBattlestaffThatFitsNowhereIsDroppedUnderThePlayer(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("wielder", USER, 120, 648))) {
            try (ContentLiveWorld.Client client = live.logIn("wielder")) {
                live.call(world -> {
                    fastrsc.server.model.player.Player p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("wielder"));
                    for (int skill : new int[] {ATTACK, MAGIC}) {
                        p.xp[skill] = SkillTable.experienceForLevel(40);
                        p.maxLevel[skill] = 40;
                        p.level[skill] = 40;
                    }
                    p.equipment[4] = new Item(BATTLESTAFF, 1, false, true);
                    while (p.inventory.size() < fastrsc.server.model.player.Player.INVENTORY_SIZE) {
                        p.inventory.add(new Item(COOKEDMEAT, 1, false, false));
                    }
                    // One of every item but the staff: the custom bank's 1592 slots (World.java:147).
                    p.bank.clear();
                    for (int id = 0; world.image.definitions().item(id) != null; id++) {
                        if (id != BATTLESTAFF) {
                            p.bank.add(new Item(id, 1, false, false));
                        }
                    }
                    return p.bank.size();
                });
                live.ticks(2);
                for (int i = 0; i < 20 && live.of("wielder", p -> p) != null; i++) {
                    client.send(102);
                    live.ticks(3);
                }
                assertTrue(live.of("wielder", p -> p) == null, "logged out:\n" + live.log());
            }
            live.ticks(3);
            try (ContentLiveWorld.Client again = live.logIn("wielder")) {
                live.ticks(5);
                String sent = again.text();
                assertEquals(1, count(sent, "You are not a high enough level to use this item"), "told once of the level");
                assertEquals(1, count(sent.toLowerCase(java.util.Locale.ROOT), "you need to have a agility level of 30"), "told the level");
                assertEquals(1, count(sent, "You need more inventory space to unequip that."), "told the inventory is full");
                assertEquals(1, count(sent, "You need more bank space to unequip that."), "told the bank is full");
                String where = live.call(world -> {
                    fastrsc.server.model.player.Player p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("wielder"));
                    long worn = java.util.Arrays.stream(p.equipment).filter(i -> i != null && i.id == BATTLESTAFF).count();
                    long pack = p.inventory.stream().filter(i -> i.id == BATTLESTAFF).count();
                    long bank = p.bank.stream().filter(i -> i.id == BATTLESTAFF).count();
                    StringBuilder ground = new StringBuilder();
                    world.ground.forEachTile((tile, items) -> {
                        for (fastrsc.server.model.GroundItem g : items) {
                            if (g.id == BATTLESTAFF && !g.removed) {
                                ground.append(" ground@").append(g.x).append(',').append(g.y).append(g.owner == p.usernameHash ? " own" : " other")
                                        .append(g.x == p.x && g.y == p.y ? " here" : " away");
                            }
                        }
                    });
                    return "worn=" + worn + " pack=" + pack + " bank=" + bank + ground;
                });
                assertEquals("worn=0 pack=0 bank=0 ground@120,648 own here", where, "the one staff, on the ground:\n" + live.log());
            }
        }
    }

    private static int count(String text, String part) {
        int n = 0;
        for (int at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1)) {
            n++;
        }
        return n;
    }
}
