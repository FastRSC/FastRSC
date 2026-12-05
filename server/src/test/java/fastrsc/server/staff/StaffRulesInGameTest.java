package fastrsc.server.staff;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;

/**
 * The staff commands that ask the website's capability in place of their plugin's rank test: with no {@code staff_rules}
 * row each runs for exactly the groups its plugin's test lets through upstream, and a row moves it,
 * a deliberate deviation (design §2, D-staff-rules-in-game).
 */
class StaffRulesInGameTest {

    /** Every group a player may hold: the staff chain, Developer, Event, Tester and User. */
    private static final int[] GROUPS = {0, 1, 2, 3, 5, 7, 8, 9, 10};

    /** Each changed command's name and how many words follow it, with its plugin, the branch's home. */
    private record Asked(String plugin, String command, int args) {}

    private static List<Asked> changed() {
        List<Asked> out = new ArrayList<>();
        for (String key : new java.util.TreeSet<>(StaffCommands.CAPABILITIES.keySet())) {
            String home = StaffCommands.home(key);
            StaffCommands.Branch branch = StaffCommands.BRANCHES.stream().filter(b -> b.key().equals(key)).findFirst().orElseThrow();
            for (String name : branch.names()) {
                for (int args = 0; args <= 3; args++) {
                    out.add(new Asked(home, name, args));
                }
            }
        }
        for (String name : List.of("setgroup", "setrank", "group", "rank")) {
            for (int args = 0; args <= 3; args++) {
                out.add(new Asked(StaffCommands.home(StaffCommands.SETGROUP), name, args));
            }
        }
        return out;
    }

    /** The least group on the staff chain that may run it, or -1 for none: upstream's from the plugin's test, ours from the rules. */
    private static Map<String, String> leastGroups(StaffRules rules) {
        Map<String, String> out = new TreeMap<>();
        for (Asked a : changed()) {
            List<Integer> before = new ArrayList<>();
            List<Integer> after = new ArrayList<>();
            for (int g : GROUPS) {
                boolean upstream = StaffCommands.reaches(a.plugin(), g);
                if (upstream) {
                    before.add(g);
                }
                if (StaffCommands.reaches(rules, a.plugin(), a.command(), a.args(), g, upstream)) {
                    after.add(g);
                }
            }
            out.put(a.plugin().substring(a.plugin().lastIndexOf('.') + 1) + " ::" + a.command() + " +" + a.args(), before + " -> " + after);
        }
        return out;
    }

    @Test
    void with_no_row_every_changed_command_runs_for_the_groups_it_runs_for_upstream() {
        Map<String, String> walked = leastGroups(StaffRules.DEFAULT);
        assertTrue(walked.size() > 100, walked.toString());
        for (Map.Entry<String, String> e : walked.entrySet()) {
            String[] beforeAfter = e.getValue().split(" -> ");
            assertEquals(beforeAfter[0], beforeAfter[1], e.getKey());
        }
        // The least rank of each, by name, as upstream's plugins give it (PlayerModerator.java:40-42, Moderator.java:49-51,
        // SuperModerator.java:37-39, Event.java:124-126).
        assertEquals("[0, 1, 2, 3, 8] -> [0, 1, 2, 3, 8]", walked.get("PlayerModerator ::mute +2"));
        assertEquals("[0, 1, 2, 3, 8] -> [0, 1, 2, 3, 8]", walked.get("PlayerModerator ::unmuteall +1"));
        assertEquals("[0, 1, 2, 3] -> [0, 1, 2, 3]", walked.get("Moderator ::ban +2"));
        assertEquals("[0, 1, 2, 3] -> [0, 1, 2, 3]", walked.get("Moderator ::kick +1"));
        assertEquals("[0, 1, 2, 3] -> [0, 1, 2, 3]", walked.get("Moderator ::addbadword +1"));
        assertEquals("[0, 1, 2] -> [0, 1, 2]", walked.get("SuperModerator ::banall +2"));
        assertEquals("[0, 1, 2] -> [0, 1, 2]", walked.get("SuperModerator ::sip +0"));
        assertEquals("[0, 1, 2, 3, 5, 7] -> [0, 1, 2, 3, 5, 7]", walked.get("Event ::setgroup +2"));
    }

    @Test
    void setgroups_change_asks_manage_ranks_as_its_branch_asked_is_admin() {
        // Event.java:1004-1007: the change of a group is the Admin's within the Event plugin's test.
        for (int g : GROUPS) {
            assertEquals(g == 0 || g == 1, StaffRules.DEFAULT.allows(g, StaffRules.Capability.MANAGE_RANKS), "group " + g);
        }
    }

    @Test
    void a_row_moves_the_command_with_the_websites_button_and_leaves_every_other_branch() {
        StaffRules rules = StaffRules.with(Map.of(StaffRules.Capability.BAN, StaffRules.PLAYER_MOD,
                StaffRules.Capability.MUTE, StaffRules.MOD, StaffRules.Capability.MANAGE_RANKS, StaffRules.PLAYER_MOD));
        String mod = StaffCommands.PLUGINS + "Moderator";
        String pmod = StaffCommands.PLUGINS + "PlayerModerator";
        String event = StaffCommands.PLUGINS + "Event";
        assertTrue(StaffCommands.reaches(rules, mod, "ban", 2, StaffRules.PLAYER_MOD, false));
        assertTrue(StaffCommands.reaches(rules, mod, "unban", 1, StaffRules.PLAYER_MOD, false));
        assertFalse(StaffCommands.reaches(rules, mod, "kick", 1, StaffRules.PLAYER_MOD, false), "::kick keeps KICK's default");
        assertFalse(StaffCommands.reaches(rules, mod, "summon", 1, StaffRules.PLAYER_MOD, false), "a branch with no capability keeps its test");
        assertFalse(StaffCommands.reaches(rules, pmod, "mute", 2, StaffRules.PLAYER_MOD, true));
        assertFalse(StaffCommands.reaches(rules, pmod, "unmuteall", 1, StaffRules.PLAYER_MOD, true));
        assertTrue(StaffCommands.reaches(rules, pmod, "check", 1, StaffRules.PLAYER_MOD, true), "::check keeps the plugin's test");
        assertTrue(StaffCommands.reaches(rules, event, "setgroup", 2, StaffRules.PLAYER_MOD, false), "a group's change");
        assertFalse(StaffCommands.reaches(rules, event, "setgroup", 1, StaffRules.PLAYER_MOD, false), "a group's read keeps Event's test");
        assertTrue(StaffCommands.reached(rules, StaffRules.PLAYER_MOD, "ban", 2));
        assertFalse(StaffCommands.reached(rules, StaffRules.PLAYER_MOD, "mute", 2));
        assertFalse(StaffCommands.reached(StaffRules.DEFAULT, StaffRules.PLAYER_MOD, "ban", 2));
        assertTrue(StaffCommands.reached(StaffRules.DEFAULT, StaffRules.PLAYER_MOD, "mute", 2));
    }

    @Test
    void only_a_branchs_home_asks_the_capability() {
        assertNotNull(StaffCommands.capability(StaffCommands.PLUGINS + "Moderator", "ban"));
        assertNull(StaffCommands.capability(StaffCommands.PLUGINS + "Moderator", "bank"), "::bank keeps Moderator's test");
        assertNull(StaffCommands.capability(StaffCommands.PLUGINS + "Event", "bank"), "and Event's branch for one account its own");
        for (String key : StaffCommands.CAPABILITIES.keySet()) {
            assertTrue(StaffCommands.KEYS.contains(key), key);
            assertNotNull(StaffCommands.capability(StaffCommands.home(key), key), key);
        }
    }
}
