package fastrsc.map;

import fastrsc.server.staff.StaffRules;
import java.util.Set;

/** The scopes of staff groups as upstream's split lets each read ({@link StaffRules#DEFAULT}). */
final class StaffScopes {

    private StaffScopes() {}

    /** A staff member of {@code group}'s scope, reading as upstream's split lets it. */
    static ViewScope of(int group) {
        Set<StaffRules.Capability> held = StaffRules.DEFAULT.held(group);
        return StaffScope.of(
                group,
                held.contains(StaffRules.Capability.LOGS_CHAT),
                held.contains(StaffRules.Capability.SEE_PRIVATE),
                held.contains(StaffRules.Capability.CHARACTER));
    }
}
