package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffRules;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What each staff group is sent of the map under upstream's split ({@link StaffRules#DEFAULT}): a Player Moderator
 * neither others' private lines nor any player's inventory and bank, a Moderator the inventories and banks but not the
 * private lines, an Admin both; and no group an invisible staff member of a senior group (Player.java:3666-3685).
 */
class StaffScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final int GROUP = FeedWorld.COLUMNS.indexOf("group|amount");

    private static ViewScope scope(int group) {
        return StaffScope.of(group, FakeSessions.reads(group));
    }

    /** A player row of {@code group}, invisible staff when {@code invisible}. */
    private static List<@Nullable Object> player(long group, boolean invisible) {
        List<@Nullable Object> r = new ArrayList<>(Collections.nCopies(FeedWorld.COLUMNS.size(), null));
        r.set(0, 7L);
        r.set(WorldWire.X, 200L);
        r.set(WorldWire.Z, 650L);
        r.set(WorldWire.NAME, "Someone");
        r.set(WorldWire.FLAGS, invisible ? FeedWorld.HIDDEN_STAFF : null);
        r.set(GROUP, group);
        return r;
    }

    private static ChatLine line(String kind, long invisibleGroup) {
        return new ChatLine(1, 1, 0, kind, "Someone", 7, "private".equals(kind) ? "Other" : null, "text", Set.of(),
                invisibleGroup);
    }

    @Test
    void aPlayerModeratorReadsNeitherPrivateLinesNorInventories() {
        ViewScope pmod = scope(StaffRules.PLAYER_MOD);
        assertFalse(pmod.hears(line("private", -1), null), "private messages are an Admin's");
        assertFalse(pmod.details(player(10, false)), "inventories and banks are a Moderator's");
        assertTrue(pmod.hears(line("public", -1), null));
        assertTrue(pmod.hears(line("global", -1), null));
        assertTrue(pmod.hears(line("clan", -1), null));
        assertNotNull(pmod.row("players", player(10, false)), "every player's row, the worlds' state");
    }

    @Test
    void aModeratorReadsInventoriesButNotPrivateLines() {
        for (int group : new int[] {StaffRules.MOD, StaffRules.SUPER_MOD}) {
            ViewScope mod = scope(group);
            assertFalse(mod.hears(line("private", -1), null), "group " + group);
            assertTrue(mod.details(player(10, false)), "group " + group);
        }
    }

    @Test
    void anAdminReadsBothAndAnOwnerIsSentEverything() {
        ViewScope admin = scope(StaffRules.ADMIN);
        assertTrue(admin.hears(line("private", -1), null));
        assertTrue(admin.details(player(10, false)));
        assertSame(ViewScope.EVERYTHING, scope(StaffRules.OWNER), "nothing kept from the most senior group");
    }

    @Test
    void anInvisibleStaffMemberIsHiddenFromEveryJuniorGroupAlone() {
        int[] groups = {StaffRules.OWNER, StaffRules.ADMIN, StaffRules.SUPER_MOD, StaffRules.MOD, StaffRules.PLAYER_MOD};
        for (int viewer : groups) {
            for (int theirs : new int[] {0, 1, 2, 3, 5, 7, 8}) {
                ViewScope s = scope(viewer);
                boolean hidden = theirs < viewer;
                List<@Nullable Object> row = player(theirs, true);
                String what = "group " + theirs + " to group " + viewer;
                assertEquals(hidden, s.row("players", row) == null, what);
                assertNotNull(s.row("players", player(theirs, false)), what + ", visible");
                assertEquals(hidden, !s.hears(line("public", theirs), row), what + ": a public line");
                assertTrue(s.hears(line("global", theirs), row), what + ": global chat reaches everyone");
                if (viewer <= StaffRules.MOD) {
                    assertEquals(!hidden, s.details(row), what + ": its inventory");
                }
            }
        }
    }

    @Test
    void theWorldPickerAndTheTicksCountNoHiddenStaff() {
        FeedWorld world = new FeedWorld(1);
        world.apply(MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,"
                + "\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}"), 0);
        world.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                + "[1,0,200,650,\"A\",2,null,10,10,3,\"l\",null,null,null,null,null,null,null,null,10],"
                + "[2,0,201,650,\"B\",2,null,10,10,3,\"l\",null,null,null,null,null,null,null,4,1]]}}}"), 640);
        assertEquals(2, ((Number) ViewScope.EVERYTHING.listing(world).get("players")).intValue());
        assertEquals(2, ((Number) scope(StaffRules.ADMIN).listing(world).get("players")).intValue());
        assertEquals(1, ((Number) scope(StaffRules.MOD).listing(world).get("players")).intValue());
        WorldWire.TickTime t = new WorldWire.TickTime(1, 10, 0, 5, 2);
        assertEquals(List.of(t), ViewScope.EVERYTHING.ticks(List.of(t)));
        assertEquals(-1, scope(StaffRules.ADMIN).ticks(List.of(t)).getFirst().players(), "a count holding the hidden");
    }

    @Test
    void aBubbleGivesAwayNoInvisibleStaffBelowTheMostSeniorGroup() {
        WorldWire.Bubble seen = new WorldWire.Bubble(200, 650, 0, 0, 201, 650);
        WorldWire.Bubble hidden = new WorldWire.Bubble(200, 650, 0, FeedWorld.HIDDEN_STAFF, 205, 655);
        assertNull(scope(StaffRules.ADMIN).bubble(List.of(hidden)));
        WorldWire.Bubble b = scope(StaffRules.ADMIN).bubble(List.of(hidden, seen));
        assertNotNull(b);
        assertEquals(201, b.aboutX(), "the tile of the record it keeps");
        assertEquals(0, b.flags());
        assertNotNull(ViewScope.EVERYTHING.bubble(List.of(hidden)));
    }

    @Test
    void aGroupThatReadsNoChatIsShownNoTypedLineOverAHead() {
        StaffScope quiet = new StaffScope(StaffRules.PLAYER_MOD, false, false, false);
        int msg = FeedWorld.COLUMNS.indexOf("msg");
        int flags = WorldWire.FLAGS;
        List<@Nullable Object> typed = player(10, false);
        typed.set(msg, "hello all");
        List<@Nullable Object> sent = quiet.row("players", typed);
        assertNotNull(sent);
        assertNull(sent.get(msg), "a public line");
        assertEquals("hello all", typed.get(msg), "the feed's row untouched");
        List<@Nullable Object> said = player(10, false);
        said.set(msg, "Hello there!");
        said.set(flags, FeedWorld.DIALOGUE);
        assertEquals("Hello there!", Objects.requireNonNull(quiet.row("npcs", said)).get(msg), "dialogue is shown");
        assertFalse(quiet.hears(line("public", -1), null));
        assertEquals("hello all", Objects.requireNonNull(scope(StaffRules.PLAYER_MOD).row("players", typed)).get(msg));
    }

    @Test
    void aStaffScopeOfOneGroupIsOneAudience() {
        assertEquals(scope(StaffRules.MOD), scope(StaffRules.MOD));
        assertFalse(scope(StaffRules.MOD).equals(scope(StaffRules.SUPER_MOD)));
    }
}
