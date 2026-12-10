package fastrsc.server.staff;

import static fastrsc.server.staff.StaffRules.ADMIN;
import static fastrsc.server.staff.StaffRules.DEV;
import static fastrsc.server.staff.StaffRules.EVENT;
import static fastrsc.server.staff.StaffRules.MOD;
import static fastrsc.server.staff.StaffRules.OWNER;
import static fastrsc.server.staff.StaffRules.PLAYER_MOD;
import static fastrsc.server.staff.StaffRules.SUPER_MOD;
import static fastrsc.server.staff.StaffRules.TESTER;
import static fastrsc.server.staff.StaffRules.USER;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffRules.Capability;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;

class StaffRulesTest {

    private static final List<Integer> GROUPS = List.of(OWNER, ADMIN, SUPER_MOD, MOD, DEV, EVENT, PLAYER_MOD, TESTER, USER);

    /** Upstream's split: who holds each capability by default. */
    private static Set<Integer> holders(Capability c) {
        return switch (c) {
            case SEARCH, ACCOUNT, HISTORY, REPORTS, WORLDS, LOGS_CHAT, AUDIT_OWN, MUTE -> Set.of(OWNER, ADMIN, SUPER_MOD, MOD, PLAYER_MOD);
            case CHARACTER, MANAGE_FILTER, LOGS_PLAY, SESSIONS, BAN, KICK, EDIT_LOCATION, EDIT_FATIGUE, AUCTION -> Set.of(OWNER, ADMIN, SUPER_MOD, MOD);
            case BAN_RELATED, IP_SANCTIONS, EDIT_QUESTS, EDIT_CACHE -> Set.of(OWNER, ADMIN, SUPER_MOD);
            case SEE_PRIVATE, AUDIT_ALL, USERS, VIEW_AS, MANAGE_RANKS, EDIT_ITEMS, FORCE_EQUIP, SPAWN_ITEMS, EDIT_STATS -> Set.of(OWNER, ADMIN);
        };
    }

    @Test
    void everyCapabilityByEveryGroup() {
        for (Capability c : Capability.values()) {
            for (int g : GROUPS) {
                assertEquals(holders(c).contains(g), StaffRules.DEFAULT.allows(g, c), c + " for group " + g);
            }
        }
    }

    @Test
    void groupsOffTheChainHoldNothing() {
        for (int g : List.of(DEV, EVENT, TESTER, USER, 4, 6, 11, -1)) {
            assertFalse(StaffRules.DEFAULT.staff(g), "group " + g);
        }
        assertTrue(StaffRules.DEFAULT.staff(PLAYER_MOD));
    }

    @Test
    void aLeastGroupMovesAlongTheChain() {
        StaffRules r = StaffRules.with(Map.of(Capability.SEE_PRIVATE, SUPER_MOD, Capability.AUDIT_ALL, OWNER));
        assertTrue(r.allows(SUPER_MOD, Capability.SEE_PRIVATE));
        assertTrue(r.allows(ADMIN, Capability.SEE_PRIVATE));
        assertFalse(r.allows(MOD, Capability.SEE_PRIVATE));
        assertFalse(r.allows(DEV, Capability.SEE_PRIVATE));
        assertTrue(r.allows(OWNER, Capability.AUDIT_ALL));
        assertFalse(r.allows(ADMIN, Capability.AUDIT_ALL));
        assertEquals(StaffRules.DEFAULT.minGroup(Capability.SEARCH), r.minGroup(Capability.SEARCH));
        StaffRules down = StaffRules.with(Map.of(Capability.CHARACTER, PLAYER_MOD));
        assertTrue(down.allows(PLAYER_MOD, Capability.CHARACTER));
        assertFalse(down.allows(TESTER, Capability.CHARACTER));
    }

    @Test
    void aGroupOffTheChainIsRefused() {
        for (int g : List.of(DEV, EVENT, TESTER, USER, 4)) {
            Map<Capability, Integer> m = new EnumMap<>(Capability.class);
            m.put(Capability.SEE_PRIVATE, g);
            assertThrows(IllegalArgumentException.class, () -> StaffRules.with(m), "group " + g);
        }
    }

    @Test
    void keysRoundTrip() {
        for (Capability c : Capability.values()) {
            assertEquals(c, Capability.ofKey(c.key()));
        }
        assertEquals("see_private", Capability.SEE_PRIVATE.key());
        assertThrows(IllegalArgumentException.class, () -> Capability.ofKey("see_ip"));
        assertThrows(IllegalArgumentException.class, () -> Capability.ofKey("read_pms"));
    }
}
