package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;

/** The staff member a staff route acts for. */
final class StaffSessions {

    private StaffSessions() {}

    /**
     * The staff member of the request's session, as the database answers for it now: its user's group, a banned user's
     * a player's; 401 for a session that no longer holds.
     */
    static StaffActor actor(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, HttpServletRequest request) {
        String token = auth.token(request);
        String peer = map.clientAddress().recorded(request);
        try {
            return backend.call(op -> op.accounts().staffActor(token, peer, policy));
        } catch (Accounts.Refused e) {
            if (e.kind() == Accounts.Refusal.DENIED) {
                throw new SiteEndpoints.Unauthorized();
            }
            throw e;
        }
    }
}
