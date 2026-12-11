package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.Accounts;
import fastrsc.map.ChatLine;
import fastrsc.map.StaffScope;
import fastrsc.map.ViewScope;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import fastrsc.web.map.StaffLogins;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * A map session's staff view as its group's capabilities give it ({@link WebSessions}): the staff's view needs
 * {@code worlds}, others' private lines {@code see_private}, a player's inventory and bank {@code character}. Under upstream's
 * split a Player Moderator holds capabilities, so it is staff's, but neither of the last two.
 */
class WebSessionsReadsTest {

    private static StaffLogins.Login login(int group, StaffRules rules, boolean staff) {
        Accounts.MapSession s = new Accounts.MapSession(
                "s1", null, Long.MAX_VALUE, "Kestrel", group, "g", staff, List.of("Kestrel"), rules.held(group), 1, "password", false);
        return WebSessions.live(s).login();
    }

    private static ChatLine pm() {
        return new ChatLine(1, 1, 0, "private", "Bravo", 2, "Carol", "psst", Set.of("carol"));
    }

    private static List<@Nullable Object> someone() {
        List<@Nullable Object> r = new ArrayList<>(Collections.nCopies(WorldWire.COLUMNS.size(), null));
        r.set(0, 2L);
        r.set(WorldWire.X, 200L);
        r.set(WorldWire.Z, 650L);
        r.set(WorldWire.NAME, "Bravo");
        return r;
    }

    @Test
    void aPlayerModeratorIsSentNeitherOthersPrivateLinesNorInventories() {
        StaffLogins.Login pmod = login(StaffRules.PLAYER_MOD, StaffRules.DEFAULT, true);
        assertTrue(pmod.staff(), "the staff's view");
        ViewScope v = scope(pmod);
        assertFalse(v.hears(pm(), null), "private messages are an Admin's");
        assertFalse(v.details(someone()), "inventories and banks are a Moderator's");
    }

    @Test
    void aModeratorIsSentInventoriesButNotOthersPrivateLines() {
        ViewScope v = scope(login(StaffRules.MOD, StaffRules.DEFAULT, true));
        assertFalse(v.hears(pm(), null));
        assertTrue(v.details(someone()));
    }

    @Test
    void anAdminIsSentBoth() {
        ViewScope v = scope(login(StaffRules.ADMIN, StaffRules.DEFAULT, true));
        assertTrue(v.hears(pm(), null));
        assertTrue(v.details(someone()));
    }

    @Test
    void aDeploymentsRulesMoveWhatEachGroupIsSent() {
        StaffRules rules = StaffRules.with(Map.of(Capability.SEE_PRIVATE, StaffRules.MOD, Capability.WORLDS, StaffRules.MOD));
        assertTrue(scope(login(StaffRules.MOD, rules, true)).hears(pm(), null), "private lines to a Moderator");
        StaffLogins.Login pmod = login(StaffRules.PLAYER_MOD, rules, true);
        assertFalse(pmod.staff(), "no worlds' state: a player's view");
        assertEquals(StaffLogins.Reads.NONE, pmod.reads());
    }

    @Test
    void aSessionThatIsNotStaffsReadsNothing() {
        StaffLogins.Login banned = login(StaffRules.ADMIN, StaffRules.DEFAULT, false);
        assertFalse(banned.staff());
        assertEquals(StaffLogins.Reads.NONE, banned.reads());
    }

    /** What a session of {@code l} is sent: the token the website mints for it, as the world scopes it. */
    private static ViewScope scope(StaffLogins.Login l) {
        return StaffScope.of(l.group(), l.reads().chat(), l.reads().pms(), l.reads().details());
    }
}
