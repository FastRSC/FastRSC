package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffAuctions;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.SharedCache;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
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
 * A realm's auction house (docs/staff-pages.md, Auction house; docs/web-frontend.md): its listings for anyone, read at
 * most once each {@link #FRESH} a realm however many ask, and a staff member's delete of one behind {@link StaffGuard},
 * handed to a world of the realm ({@link StaffAuctions}). A delete is answered once the world makes or refuses it, or as
 * pending (202) after {@link #WAIT}, its page asking again by the id it drew until it is.
 */
@RestController
class AuctionEndpoints {

    /** How long the listings read for a realm are served before they are read again. */
    static final Duration FRESH = Duration.ofSeconds(5);
    /** How long a delete waits for its world. */
    static final Duration WAIT = Duration.ofSeconds(5);

    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final StaffEditsHub edits;
    private final Map<String, Read> read = new ConcurrentHashMap<>();

    private record Read(long atNanos, Map<String, Object> body) {}

    AuctionEndpoints(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, StaffEditsHub edits) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.edits = edits;
    }

    /**
     * The realm's listings as the game's auction house shows them to players, for anyone: {@code {"listings": [{"handle",
     * "item", "amount", "price", "seller"}]}}, {@code price} the whole listing's, in the order listed; none for a realm
     * without the auction house; 404 for a realm the site does not serve.
     */
    @GetMapping("/api/auctions/{realm}")
    ResponseEntity<Map<String, Object>> listings(@PathVariable String realm) {
        if (map.realms().stream().noneMatch(r -> r.key().equals(realm))) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no realm " + realm);
        }
        Read r = read.get(realm);
        if (r == null || System.nanoTime() - r.atNanos() > FRESH.toNanos()) {
            synchronized (read) {
                r = read.get(realm);
                if (r == null || System.nanoTime() - r.atNanos() > FRESH.toNanos()) {
                    List<StaffAuctions.Listing> ls = backend.call(op -> op.staffAuctions().listings(realm));
                    List<Map<String, Object>> rows = new ArrayList<>();
                    for (StaffAuctions.Listing l : ls) {
                        rows.add(Map.of("handle", l.handle(), "item", l.item(), "amount", l.amount(), "price", l.price(), "seller", l.seller()));
                    }
                    r = new Read(System.nanoTime(), Map.of("listings", rows));
                    read.put(realm, r);
                }
            }
        }
        return ResponseEntity.ok()
                .header(HttpHeaders.CACHE_CONTROL, "no-store")
                .header(SharedCache.HEADER, SharedCache.keep((int) FRESH.toSeconds()))
                .body(r.body());
    }

    /** A delete: the id the page drew for it, and the listing's handle. */
    public record DeleteBody(@Nullable String id, @Nullable String listing) {}

    /** The listing deleted by the world ({@link StaffAuctions#delete}). */
    @PostMapping("/api/staff/auctions/{realm}/deletes")
    ResponseEntity<Map<String, Object>> delete(@PathVariable String realm, @RequestBody(required = false) @Nullable DeleteBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.id() == null || body.listing() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a delete names its id and the listing");
        }
        StaffAuctions.Outcome asked = backend.call(op -> op.staffAuctions().delete(a, body.id(), realm, body.listing()));
        StaffAuctions.Outcome o = asked;
        if (!asked.done()) {
            StaffAuctions.Outcome waited = backend.call(op -> edits.bell().awaitAuction(a, asked.requestId(), WAIT));
            o = waited == null ? asked : waited;
        }
        if (o.status().equals("applied")) {
            read.remove(realm);
        }
        return answer(o);
    }

    /** The delete {@code id} once it is made or refused, or as it stands after {@link #WAIT}. */
    @GetMapping("/api/staff/auctions/deletes/{id}")
    ResponseEntity<Map<String, Object>> outcome(@PathVariable String id, HttpServletRequest request) {
        StaffActor a = actor(request);
        StaffAuctions.Outcome o = backend.call(op -> edits.bell().awaitAuction(a, id, WAIT));
        if (o == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such delete");
        }
        if (o.status().equals("applied")) {
            read.remove(o.realm());
        }
        return answer(o);
    }

    private static ResponseEntity<Map<String, Object>> answer(StaffAuctions.Outcome o) {
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("id", o.requestId());
        out.put("status", o.status());
        out.put("line", o.line());
        out.put("world", o.world());
        out.put("issuer", o.issuer());
        out.put("atMs", o.atMs());
        return ResponseEntity.status(o.done() ? HttpStatus.OK : HttpStatus.ACCEPTED).header(HttpHeaders.CACHE_CONTROL, "no-store").body(out);
    }

    private StaffActor actor(HttpServletRequest request) {
        return StaffSessions.actor(backend, auth, map, policy, request);
    }
}
