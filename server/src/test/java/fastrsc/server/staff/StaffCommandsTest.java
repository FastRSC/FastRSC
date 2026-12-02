package fastrsc.server.staff;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * The staff command switches as a conf sets them, a deliberate deviation (design §2, D-staff-commands): every command on
 * unless its key says off, an alias following its command, and a key that names no command, an alias or a value other than
 * on and off refused as {@link Settings#read} reads the conf, which a live boot ends with exit status 2 (Main.java).
 */
class StaffCommandsTest {

    private static final String MOD = StaffCommands.PLUGINS + "Moderator";
    private static final String EVENT = StaffCommands.PLUGINS + "Event";
    private static final String ADMINS = StaffCommands.PLUGINS + "Admins";

    private static StaffCommands read(Map<String, String> keys) {
        return StaffCommands.read(new ConfSettings(keys));
    }

    @Test
    void every_command_is_on_unless_its_key_says_off() {
        StaffCommands none = read(Map.of());
        assertEquals(Set.of(), none.offKeys());
        assertTrue(none.auctionDelete());
        assertNull(none.off(MOD, "ban"));
        StaffCommands some = read(Map.of("staff_command_ban", "off", "staff_command_kick", "on", "staff_command_teleport", "OFF"));
        assertEquals(Set.of("ban", "teleport"), some.offKeys());
        assertEquals("ban", some.off(MOD, "ban"));
        assertNull(some.off(MOD, "kick"));
        assertEquals("staff commands off: ::ban, ::teleport", some.describe());
        assertEquals(StaffCommands.ALL_ON.offKeys(), none.offKeys());
    }

    @Test
    void an_alias_follows_its_command_in_its_own_plugin_only() {
        StaffCommands off = read(Map.of("staff_command_teleport", "off", "staff_command_info", "off"));
        for (String alias : new String[] {"teleport", "tp", "tele", "town", "goto", "tpto", "teleportto", "tpat"}) {
            assertEquals("teleport", off.off(EVENT, alias), alias);
        }
        assertEquals("info", off.off(MOD, "about"));
        assertNull(off.off(ADMINS, "teleport"), "a plugin with no such branch is not switched");
        assertNull(off.off(StaffCommands.PLUGINS + "RegularPlayer", "info"), "a player's command is not a staff command");
        assertNull(off.off(MOD, "nosuchcommand"));
    }

    @Test
    void a_prefix_branch_takes_every_name_it_starts_and_a_split_branch_has_two_keys() {
        StaffCommands off = read(Map.of("staff_command_defineslot", "off", "staff_command_possess", "off"));
        assertEquals("defineslot", off.off(MOD, "defineslot3"));
        assertEquals("possess", off.off(EVENT, "pr"));
        assertNull(off.off(EVENT, "possessnpc"), "::possessnpc has its own key");
        assertNull(off.off(EVENT, "pnpc"));
        assertEquals("possessnpc", StaffCommands.keyOf(EVENT, "posnpc"));
    }

    @Test
    void a_name_two_plugins_take_is_each_ones_branch() {
        StaffCommands off = read(Map.of("staff_command_bank", "off"));
        assertEquals("bank", off.off(MOD, "bank"));
        assertEquals("bank", off.off(EVENT, "quickbank"), "the account-named-shar branch follows ::bank");
        assertNull(off.off(ADMINS, "quickbank"), "the administrator's ::quickbank has its own key");
        assertEquals("groupteleport", StaffCommands.keyOf(EVENT, "grouptp"), "the first of two branches that take a name");
    }

    @Test
    void the_boot_refuses_a_key_that_names_no_command_an_alias_or_capitals_and_a_value_not_on_or_off() {
        assertEquals("staff_command_bann names no staff command (docs/deploy.md, Staff commands)",
                assertThrows(ConfigException.class, () -> read(Map.of("staff_command_bann", "off"))).getMessage());
        assertEquals("staff_command_tp names ::tp, an alias of ::teleport: the key is staff_command_teleport (docs/deploy.md, Staff commands)",
                assertThrows(ConfigException.class, () -> read(Map.of("staff_command_tp", "off"))).getMessage());
        assertTrue(assertThrows(ConfigException.class, () -> read(Map.of("staff_command_removeFormerName", "off"))).getMessage()
                .contains("the key is staff_command_removeformername"));
        assertEquals("staff_command_ban is on or off, not false (docs/deploy.md, Staff commands)",
                assertThrows(ConfigException.class, () -> read(Map.of("staff_command_ban", "false"))).getMessage());
        assertEquals("staff_auction_delete is on or off, not no (docs/deploy.md, Staff commands)",
                assertThrows(ConfigException.class, () -> read(Map.of("staff_auction_delete", "no"))).getMessage());
        Map<String, String> conf = new HashMap<>(Map.of("store_host", "localhost:5432", "store_database", "x", "staff_command_about", "off"));
        assertTrue(assertThrows(ConfigException.class, () -> Settings.read(new ConfSettings(conf), 640, false)).getMessage()
                .contains("an alias of ::info"), "the settings' read refuses it");
    }

    @Test
    void the_auction_house_delete_has_its_own_key() {
        assertFalse(read(Map.of("staff_auction_delete", "off")).auctionDelete());
        assertTrue(read(Map.of("staff_auction_delete", "on")).auctionDelete());
        assertEquals("staff commands off: none; the auction house's staff delete off",
                read(Map.of("staff_auction_delete", "off")).describe());
    }

    /** The staff items' switches, a deliberate deviation (design §2, D-staff-items). */
    @Test
    void a_staff_item_has_its_own_key_and_an_unknown_one_refuses_the_boot() {
        StaffCommands off = read(Map.of("staff_item_resetcrystal", "off", "staff_item_fluffs", "on"));
        assertFalse(off.itemOn("resetcrystal"));
        assertTrue(off.itemOn("fluffs"));
        assertTrue(off.itemOn("biggum"));
        assertEquals("staff commands off: none; staff items off: resetcrystal", off.describe());
        assertTrue(assertThrows(ConfigException.class, () -> read(Map.of("staff_item_crystal", "off"))).getMessage()
                .startsWith("staff_item_crystal names no staff item, which are biggum, fluffs, partychest, resetcrystal, superchisel"));
        assertThrows(IllegalArgumentException.class, () -> off.itemOn("crystal"));
    }

    @Test
    void the_table_has_a_key_per_command() {
        assertEquals(209, StaffCommands.KEYS.size());
        assertEquals(210, StaffCommands.BRANCHES.size(), "::bank's two plugins, one key");
        for (StaffCommands.Branch b : StaffCommands.BRANCHES) {
            assertEquals(b.key(), b.key().toLowerCase(java.util.Locale.ROOT));
            assertEquals(b.key(), StaffCommands.keyOf(StaffCommands.PLUGINS + b.plugin(), b.names().getFirst()), b.toString());
        }
    }
}
