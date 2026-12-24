package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.StaffReads;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** How the audit words its rows ({@link AuditLines}): each action's label, who did it and its one plain line. */
class AuditLinesTest {

    private static final long AT = 1_700_000_000_000L;
    private static final long HOUR = 3_600_000L;

    private static StaffReads.StaffRow row(String action, String issuer, Long issuerUser, int world, String account, String user,
            Map<String, Object> detail) {
        return new StaffReads.StaffRow(1, AT, world, account == null ? null : 7L, account, null, issuer, null, action, detail, null,
                user == null ? null : 9L, issuerUser, user, issuerUser == null ? null : "abcd1234");
    }

    private static StaffReads.StaffRow row(String action, Map<String, Object> detail) {
        return row(action, "Kestrel", 3L, 0, "Wren", null, detail);
    }

    private static String line(String action, Map<String, Object> detail) {
        return AuditLines.line(row(action, detail));
    }

    @SafeVarargs
    private static Map<String, Object> map(Map.Entry<String, Object>... e) {
        Map<String, Object> m = new LinkedHashMap<>();
        for (Map.Entry<String, Object> x : e) {
            m.put(x.getKey(), x.getValue());
        }
        return m;
    }

    private static Map.Entry<String, Object> e(String k, Object v) {
        return new java.util.AbstractMap.SimpleEntry<>(k, v);
    }

    @Test
    void anEditShowsWhatItReadAndWhatItLeft() {
        Map<String, Object> stat = map(e("realm", "kimchi"), e("op", map(e("kind", "stat"), e("skill", 2), e("current", 120), e("max", 120))),
                e("before", map(e("current", 99), e("max", 99), e("xp", 52_000_000))),
                e("after", map(e("current", 120), e("max", 120), e("xp", 99_000_000))), e("result", "set Strength to 120/120"));
        assertEquals("set Strength 99 → 120", line("staff_edit", stat));

        Map<String, Object> spawn = map(e("op", map(e("kind", "spawn"), e("to", "inventory"), e("item", 10), e("amount", 2_000_000_000))),
                e("before", map(e("inventory", 0), e("bank", 0), e("equipment", 0))),
                e("after", map(e("inventory", 2_000_000_000), e("bank", 0), e("equipment", 0))),
                e("result", "made 2000000000 Coins in the inventory"));
        assertEquals("made 2000000000 Coins in the inventory (inventory 0 → 2,000,000,000)", line("staff_edit", spawn));

        assertEquals("moved from (120, 648) to (220, 440)", line("staff_edit", map(e("op", map(e("kind", "location"), e("x", 220), e("y", 440))),
                e("before", map(e("x", 120), e("y", 648))), e("after", map(e("x", 220), e("y", 440))), e("result", "moved"))));
        assertEquals("set fatigue 10% → 100%", line("staff_edit", map(e("op", map(e("kind", "fatigue"), e("percent", 100))),
                e("before", map(e("fatigue", 15_000))), e("after", map(e("fatigue", 150_000))), e("result", "set fatigue to 100%"))));
        assertEquals("set Black knight's fortress not started → complete", line("staff_edit", map(e("op", map(e("kind", "quest"), e("quest", 0),
                e("stage", -1))), e("before", map(e("stage", null))), e("after", map(e("stage", -1))), e("result", "set quest 0 to stage -1"))));
        assertEquals("set cache key k (none) → 5", line("staff_edit", map(e("op", map(e("kind", "cache"), e("key", "k"))),
                e("before", map(e("value", null))), e("after", map(e("type", "int"), e("value", "5"))), e("result", "set cache key k to 5"))));
        assertEquals("equipped Bronze sword", line("staff_edit", map(e("op", map(e("kind", "equip"))), e("before", map(e("70 inventory", 1))),
                e("after", map(e("70 inventory", 0))), e("result", "equipped Bronze sword"))));
        assertEquals("set Attack 5/10 → 10", line("staff_edit", map(e("op", map(e("kind", "stat"))), e("before", map(e("current", 5), e("max", 10))),
                e("after", map(e("current", 10), e("max", 10))), e("result", "set Attack to 10/10"))));
        assertEquals("set Cooking experience 13,034,431 → 14,000,000 (99 → 100)", line("staff_edit", map(e("op", map(e("kind", "xp"), e("skill", 7),
                e("xp", 14_000_000))), e("before", map(e("current", 99), e("max", 99), e("xp", 52_137_724))),
                e("after", map(e("current", 100), e("max", 100), e("xp", 56_000_000))),
                e("result", "set Cooking experience to 14,000,000 at 100/100"))),
                "whole experience, the stored quarter points over 4; the levels where they moved");
        assertEquals("set Attack experience 1,154 → 1,200", line("staff_edit", map(e("op", map(e("kind", "xp"))),
                e("before", map(e("current", 5), e("max", 10), e("xp", 4_616))), e("after", map(e("current", 5), e("max", 10), e("xp", 4_800))),
                e("result", "set Attack experience to 1,200 at 5/10"))), "no levels where none moved");
        assertEquals("declined the trade; set Attack 5/10 → 10; moved from (120, 648) to (220, 440)", line("staff_edit", map(
                e("op", map(e("kind", "batch"), e("edits", List.of(map(e("kind", "stat"), e("skill", 0)), map(e("kind", "location")))))),
                e("before", List.of(map(e("current", 5), e("max", 10)), map(e("x", 120), e("y", 648)))),
                e("after", List.of(map(e("current", 10), e("max", 10)), map(e("x", 220), e("y", 440)))),
                e("result", "declined the trade\nset Attack to 10/10\nmoved to (220, 440) from (120, 648)"))), "a batch: each edit as its own");
        assertEquals("made 1 Coins in the bank", line("staff_edit", map(e("result", "made 1 Coins in the bank"))), "an edit's line alone, "
                + "without what it read");
    }

    @Test
    void aGroupChangeSaysFromWhatWhereTheRowStoredIt() {
        assertEquals("Admin → Owner", line("setgroup", map(e("rank", 0), e("from", 1))));
        assertEquals("User → Moderator", line("setgroup", map(e("rank", 3), e("from_rank", 10), e("kick_world", 0))));
        assertEquals("set to Owner", line("setgroup", map(e("rank", 0))), "a row that stored the new group alone");
    }

    @Test
    void sanctionsSayWhatTheyDidAndForHowLong() {
        assertEquals("banned for 1 h, kicked from world 1", line("ban", map(e("banned_until_ms", AT + HOUR), e("kick_world", 1))));
        assertEquals("banned for good: \"botting\"", line("ban", map(e("minutes", -1), e("banned_until_ms", -1), e("reason", "botting"))));
        assertEquals("unbanned", line("unban", map(e("minutes", 0), e("banned_until_ms", 0))));
        assertEquals("mute for 1 d", line("mute", map(e("minutes", 1440), e("global", false))));
        assertEquals("global mute for 30 min, shadow", line("mute", map(e("minutes", 30), e("global", true), e("shadow", true))));
        assertEquals("mute for 2 h, global mute for 2 h", line("mute", map(e("mute_expires", String.valueOf(AT + 2 * HOUR)),
                e("global_mute", String.valueOf(AT + 2 * HOUR)))));
        assertEquals("mute lifted", line("mute", map(e("mute_expires", "0"))));
        assertEquals("kicked from world 2", line("kick", map(e("kick_world", 2))));
        assertEquals("kicked", line("kick", map()));
        assertEquals("muted an address for 1 h: \"spam\"", line("ipmute", map(e("minutes", 60), e("until_ms", AT + HOUR), e("reason", "spam"))),
                "an address the reader may not see is not named");
        assertEquals("banned 10.0.0.1 for good", line("ipban", map(e("ip", "10.0.0.1"), e("minutes", -1))));
        assertEquals("IP ban lifted on 10.0.0.1", line("ipban", map(e("ip", "10.0.0.1"), e("minutes", 0))));
    }

    @Test
    void usersAndLoginsAreNamedByHandleAndUsername() {
        StaffReads.StaffRow moved = row("user_account_moved", "operator", null, 0, "test999", "xyz",
                map(e("from_user", "abc"), e("to_user", "xyz")));
        assertEquals("test999 moved from @abc to @xyz", AuditLines.line(moved));
        assertEquals("linked Discord (b_o_f_h)", line("user_login_linked", map(e("provider", "discord"), e("login", "b_o_f_h"))));
        assertEquals("unlinked Discord", line("user_login_unlinked", map(e("provider", "discord"))), "a login whose name the row lacks");
        assertEquals("moved Discord (b_o_f_h) to a deleted user",
                line("user_login_moved", map(e("provider", "discord"), e("login", "b_o_f_h"), e("to_user", StaffReads.DELETED))));
        assertEquals("online limit 3", line("user_online_limit", map(e("online_limit", "3"))));
        assertEquals("online limit back to the default", line("user_online_limit", map(e("online_limit", "default"))));
        assertEquals("signed up with Discord (b_o_f_h)", line("user_made", map(e("provider", "discord"), e("login", "b_o_f_h"))));
        assertEquals("made account Wren", line("account_made", map(e("name", "Wren"))));
        assertEquals("Bob → Robert", line("rename", map(e("from", "Bob"), e("to", "Robert"))));
    }

    @Test
    void logoutsAndSessionsSayWhatHappened() {
        assertEquals("logged out of world 1: signed out on the website", AuditLines.line(row("logout", "logout", null, 0, "Wren", null,
                map(e("kick_world", 1)))));
        assertEquals("logged out (not online): session revoked", AuditLines.line(row("logout", "session revoked", null, 0, "Wren", null,
                map(e("kick_world", 0)))));
        assertEquals("logged out of world 1", AuditLines.line(row("logout", "operator", null, 0, "Wren", null, map(e("kick_world", 1)))));
        assertEquals("signed in", line("map_session", map(e("event", "login"))));
        assertEquals("signed out", line("map_session", map(e("event", "end"), e("reason", "logout"))));
        assertEquals("session expired", line("map_session", map(e("event", "end"), e("reason", "expired"))));
        assertEquals("session ended: login unlinked", line("map_session", map(e("event", "end"), e("reason", "revoked: login unlinked"))));
        assertEquals("opened a website session for @test1234 lasting 1 h", AuditLines.line(row("operator_session", "operator", null, 0, null,
                "test1234", map(e("event", "login"), e("until_ms", String.valueOf(AT + HOUR))))));
        assertEquals("opened a website session \"site-test\" for @test1234 lasting 1 h", AuditLines.line(row("operator_session", "operator",
                null, 0, null, "test1234", map(e("event", "login"), e("until_ms", String.valueOf(AT + HOUR)), e("label", "site-test")))));
        assertEquals("viewed the characters (\"Wr\", radium)", line("staff_read", map(e("op", "characters"),
                e("args", map(e("realm", "radium"), e("q", "Wr"), e("limit", 100))), e("rows", 1))));
        assertEquals("searched users by login \"wre\": 2 found", line("user_lookup", map(e("read", "users"), e("by", "login"), e("q", "wre"),
                e("found", List.of("a", "b")))));
        assertEquals("::kick wren", line("staff_command", map(e("command", "::kick"), e("arguments", "wren"), e("result", "ran"))));
        assertEquals("::spawn (off)", line("staff_command", map(e("command", "::spawn"), e("arguments", ""), e("result", "off"))));
        assertEquals("viewing as @test1234 for 1 h", AuditLines.line(row("view_as", "Heron", 2L, 0, null, "test1234",
                map(e("event", "start"), e("as", "test1234"), e("until_ms", AT + HOUR)))));
        assertEquals("ended viewing as @test1234", AuditLines.line(row("view_as", "Heron", 2L, 0, null, "test1234",
                map(e("event", "end"), e("reason", "logout")))));
        assertEquals("viewing as @test1234 expired", AuditLines.line(row("view_as", "Heron", 2L, 0, null, "test1234",
                map(e("event", "end"), e("reason", "expired")))));
        assertEquals("viewing as @test1234 ended: View as no longer allowed", AuditLines.line(row("view_as", "Heron", 2L, 0, null,
                "test1234", map(e("event", "end"), e("reason", "revoked: View as no longer allowed")))));
        assertEquals("made test login Tester", line("user_made", map(e("label", "Tester"), e("test", "true"))));
        assertEquals("View as", AuditLines.label("view_as"));
        assertFalse(AuditLines.routine("view_as"));
    }

    @Test
    void byIsAlwaysAPersonOrALabelledSystemActor() {
        assertEquals(AuditLines.OPERATOR, AuditLines.by(row("setgroup", "operator", null, 0, "Wren", null, map())));
        assertEquals(AuditLines.PLAYER, AuditLines.by(row("account_made", "self", 9L, 0, "Wren", null, map())));
        assertEquals(AuditLines.PLAYER, AuditLines.by(row("logout", "logout", null, 0, "Wren", null, map())));
        assertEquals(AuditLines.PLAYER, AuditLines.by(row("logout", "Wren", null, 1, "Wren", null, map())));
        assertEquals(AuditLines.OPERATOR, AuditLines.by(row("logout", "operator", null, 0, "Wren", null, map())));
        assertEquals(AuditLines.SYSTEM, AuditLines.by(row("in play", null, null, 1, "Wren", null, map())));
        assertEquals("Kestrel", AuditLines.by(row("ban", map())));
    }

    @Test
    void actionsHaveReadableLabels() {
        assertEquals("Login moved", AuditLines.label("user_login_moved"));
        assertEquals("Group change", AuditLines.label("setgroup"));
        assertEquals("Website session", AuditLines.label("map_session"));
        assertEquals("Staff log: Mute", AuditLines.label("staff_log 0"));
        assertEquals("Staff log: ipmute", AuditLines.label("staff_log ipmute"));
        assertEquals("Something new", AuditLines.label("something_new"));
        assertTrue(AuditLines.routine("staff_read") && AuditLines.routine("map_session") && AuditLines.routine("user_lookup")
                && AuditLines.routine("operator_session"));
        assertFalse(AuditLines.routine("staff_edit") || AuditLines.routine("logout"));
    }
}
