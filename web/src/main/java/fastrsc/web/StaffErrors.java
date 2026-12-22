package fastrsc.web;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Users;
import java.util.LinkedHashMap;
import java.util.Map;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.RestControllerAdvice;

/**
 * The website's own routes' failures as {@code {"error", "message"}}: 503 {@code database_unavailable} for a call the
 * database could not answer, 500 {@code internal} for any other failure of it, 401 {@code unauthorized} for no session,
 * a user's next account asked for too soon as 429 {@code rate_limited} with {@code Retry-After} and {@code nextMs} (epoch
 * ms), and a refusal of the admin module's as its kind says.
 */
@RestControllerAdvice(basePackageClasses = StaffErrors.class)
class StaffErrors {

    static final String UNAVAILABLE = "database_unavailable";
    static final String UNAVAILABLE_MESSAGE = "database unavailable";
    /** A user or a character asked for by a request that names no public client, under {@code public_clients_only}. */
    static final String ADDRESS = "address";
    static final String ADDRESS_MESSAGE = "no public client address: the website's proxy names none";

    private static final Logger LOG = LoggerFactory.getLogger(StaffErrors.class);

    @ExceptionHandler(Backend.Unavailable.class)
    ResponseEntity<Map<String, Object>> unavailable(Backend.Unavailable e) {
        return error(503, UNAVAILABLE, UNAVAILABLE_MESSAGE);
    }

    @ExceptionHandler(SiteEndpoints.Unauthorized.class)
    ResponseEntity<Map<String, Object>> unauthorized(SiteEndpoints.Unauthorized e) {
        return error(401, "unauthorized", e.getMessage());
    }

    @ExceptionHandler(fastrsc.backbone.admin.Launchers.TooManyTries.class)
    ResponseEntity<Map<String, Object>> tooManyTries(fastrsc.backbone.admin.Launchers.TooManyTries e) {
        return ResponseEntity.status(429).header(HttpHeaders.RETRY_AFTER, "600").header(HttpHeaders.CACHE_CONTROL, "no-store")
                .body(Map.of("error", "rate_limited", "message", e.getMessage()));
    }

    @ExceptionHandler(Users.TooSoon.class)
    ResponseEntity<Map<String, Object>> tooSoon(Users.TooSoon e) {
        long wait = Math.max(0, e.atMs() - System.currentTimeMillis());
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("error", "rate_limited");
        o.put("message", e.getMessage());
        o.put("nextMs", e.atMs());
        return ResponseEntity.status(429).header(HttpHeaders.RETRY_AFTER, String.valueOf((wait + 999) / 1000))
                .header(HttpHeaders.CACHE_CONTROL, "no-store").body(o);
    }

    /** A refusal of the admin module's, with its reason: what the user or staff member asked breaks a rule. */
    @ExceptionHandler(Accounts.Refused.class)
    ResponseEntity<Map<String, Object>> refused(Accounts.Refused e) {
        return switch (e.kind()) {
            case NOT_FOUND -> error(404, "not_found", e.getMessage());
            case TAKEN, ONLINE, REPEAT -> error(409, "taken", e.getMessage());
            case FORBIDDEN -> error(403, "forbidden", e.getMessage());
            case FIRST_CHARACTER -> error(403, "first_character", e.getMessage());
            case IN_FORCE -> error(409, "in_force", e.getMessage());
            case STEP_UP -> error(403, "step_up", e.getMessage());
            case DENIED -> error(401, "unauthorized", "no session: sign in first");
            case RULES, BAD_EXPORT -> error(400, "rules", e.getMessage());
        };
    }

    /** A change of a user's script files or hosted bots refused, with its status and details. */
    @ExceptionHandler(fastrsc.backbone.admin.HostedRefused.class)
    ResponseEntity<Map<String, Object>> hosted(fastrsc.backbone.admin.HostedRefused e) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("error", e.error());
        o.put("message", e.getMessage());
        o.putAll(e.details());
        ResponseEntity.BodyBuilder b = ResponseEntity.status(e.status()).header(HttpHeaders.CACHE_CONTROL, "no-store");
        if (e.status() == 429) {
            b.header(HttpHeaders.RETRY_AFTER, "60");
        }
        return b.body(o);
    }

    @ExceptionHandler(Database.DatabaseException.class)
    ResponseEntity<Map<String, Object>> database(Database.DatabaseException e) {
        if (Database.connectionLost(e) || Database.poolTimeout(e)) {
            return error(503, UNAVAILABLE, UNAVAILABLE_MESSAGE);
        }
        LOG.warn("a staff route failed", e);
        return error(500, "internal", "the request failed; the server's log says why");
    }

    static ResponseEntity<Map<String, Object>> error(int status, String kind, String message) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("error", kind);
        o.put("message", message);
        return ResponseEntity.status(status).header(HttpHeaders.CACHE_CONTROL, "no-store").body(o);
    }
}
