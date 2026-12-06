package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffEdits;
import fastrsc.server.staff.StaffEdit;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.time.Duration;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

/**
 * A staff member's edits of a character (docs/staff-edits.md, {@code staff-api.yaml}) under {@code /api/staff} behind
 * {@link StaffGuard}: each the admin module's {@link StaffEdits}, which refuses it below its capability. An edit is
 * answered once it is made or refused, or as pending (202) after {@link #WAIT}, its page asking again by its id until it
 * is. An edit is named by the id its page drew, so one sent again is answered as the first was.
 */
@RestController
class StaffEditEndpoints {

    /** How long a request waits for the world holding the character to make the edit. */
    static final Duration WAIT = Duration.ofSeconds(5);

    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final StaffEditsHub edits;

    StaffEditEndpoints(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, StaffEditsHub edits) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.edits = edits;
    }

    /** An edit: the id the page drew for it, and the edit ({@link StaffEdit#json}'s fields). */
    public record EditBody(@Nullable String id, @Nullable Map<String, Object> edit) {}

    /** The edit of the character made where it is ({@link StaffEdits#submit}). */
    @PostMapping("/api/staff/characters/{realm}/{name}/edits")
    ResponseEntity<Map<String, Object>> edit(@PathVariable String realm, @PathVariable String name, @RequestBody(required = false)
            @Nullable EditBody body, HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.id() == null || body.edit() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "an edit names its id and the edit");
        }
        StaffEdit e;
        try {
            e = StaffEdit.of(body.edit());
        } catch (IllegalArgumentException x) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, x.getMessage());
        }
        StaffEdits.Outcome o = backend.call(op -> op.staffEdits().submit(a, body.id(), name, realm, e));
        if (!o.done()) {
            StaffEdits.Outcome waited = backend.call(op -> edits.bell().await(a, o.requestId(), WAIT));
            return answer(waited == null ? o : waited);
        }
        return answer(o);
    }

    /** The edit {@code id} once it is made or refused, or as it stands after {@link #WAIT}. */
    @GetMapping("/api/staff/edits/{id}")
    ResponseEntity<Map<String, Object>> outcome(@PathVariable String id, HttpServletRequest request) {
        StaffActor a = actor(request);
        StaffEdits.Outcome o = backend.call(op -> edits.bell().await(a, id, WAIT));
        if (o == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such edit");
        }
        return answer(o);
    }

    private static ResponseEntity<Map<String, Object>> answer(StaffEdits.Outcome o) {
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("id", o.requestId());
        out.put("status", o.status());
        out.put("line", o.line());
        out.put("op", o.opObject());
        out.put("before", o.beforeObject());
        out.put("after", o.afterObject());
        out.put("world", o.world());
        out.put("issuer", o.issuer());
        out.put("atMs", o.atMs());
        return ResponseEntity.status(o.done() ? HttpStatus.OK : HttpStatus.ACCEPTED).header(HttpHeaders.CACHE_CONTROL, "no-store").body(out);
    }

    private StaffActor actor(HttpServletRequest request) {
        return StaffSessions.actor(backend, auth, map, policy, request);
    }
}
