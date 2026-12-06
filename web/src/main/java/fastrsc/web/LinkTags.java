package fastrsc.web;

import fastrsc.web.map.MapSettings;
import fastrsc.web.map.RealmCard3d;
import jakarta.servlet.http.HttpServletRequest;
import java.net.URI;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import org.jspecify.annotations.Nullable;
import org.springframework.web.util.HtmlUtils;
import org.springframework.web.util.UriUtils;

/**
 * The link-preview tags a page is sent with (Open Graph and Twitter's, read by Discord and the like, which run no
 * script): {@code og:site_name}, {@code og:type}, {@code og:title}, {@code og:description} while a count is known,
 * {@code og:url}, {@code og:image} with its size, {@code twitter:card} and {@code theme-color}. Every page's card is the
 * home page's: {@link #HEADLINE}, each realm's online count, the image of the realm of the world with the most players
 * now ({@link #busiest}); only {@code og:url} is the page's own.
 *
 * Every URL is absolute, on {@code site.public_url}, else on the request's own scheme and host. The image is {@link
 * RealmCard3d}'s, its {@code ?v=} the frame of now ({@link RealmCard3d#frame}), which that image is; a realm without a
 * 3D card has none. A preview cached by its image's address moves on with it.
 */
final class LinkTags {

    static final String SITE = "FastRSC";
    /** The home page's headline (web/frontend content.ts, HEADLINE). */
    static final String HEADLINE = SITE + " · RSC botting server";
    /** The site's accent (rsc-map-renderer viewer tokens.css, --ov-accent). */
    static final String THEME = "#e9b949";

    private LinkTags() {}

    /** What a page's card says and shows: its image the card of realm {@code realm}, none for null. */
    record Card(String title, @Nullable String description, @Nullable String realm) {}

    /**
     * The tags of the page at {@code request}, its worlds as {@code /api/worlds} lists them ({@code listing}), {@code
     * hasCard} whether a realm has a 3D card.
     */
    static String of(HttpServletRequest request, MapSettings settings, @Nullable URI publicUrl, boolean forwardedHttps,
            List<Map<String, Object>> listing, Predicate<String> hasCard, long nowMs) {
        String path = request.getRequestURI().substring(request.getContextPath().length());
        Card card = card(settings.realms(), listing);
        String base = base(publicUrl, request, forwardedHttps);
        String query = request.getQueryString();
        Map<String, String> tags = new LinkedHashMap<>();
        tags.put("og:site_name", SITE);
        tags.put("og:type", "website");
        tags.put("og:title", card.title());
        if (card.description() != null) {
            tags.put("og:description", card.description());
        }
        tags.put("og:url", base + path + (query == null ? "" : "?" + query));
        if (card.realm() != null && hasCard.test(card.realm())) {
            tags.put("og:image", base + "/api/realms/" + UriUtils.encodePathSegment(card.realm(), "UTF-8")
                    + "/card.jpg?v=" + RealmCard3d.frame(nowMs));
            tags.put("og:image:type", "image/jpeg");
            tags.put("og:image:width", String.valueOf(RealmCard3d.WIDTH));
            tags.put("og:image:height", String.valueOf(RealmCard3d.HEIGHT));
            tags.put("twitter:card", "summary_large_image");
        }
        StringBuilder out = new StringBuilder();
        for (Map.Entry<String, String> t : tags.entrySet()) {
            String attr = t.getKey().startsWith("og:") ? "property" : "name";
            out.append("<meta ").append(attr).append("=\"").append(t.getKey()).append("\" content=\"")
                    .append(HtmlUtils.htmlEscape(t.getValue(), "UTF-8")).append("\" />");
        }
        out.append("<meta name=\"theme-color\" content=\"").append(THEME).append("\" />");
        return out.toString();
    }

    /** The site's root as browsers reach it, without a trailing slash. */
    private static String base(@Nullable URI publicUrl, HttpServletRequest request, boolean forwardedHttps) {
        if (publicUrl != null) {
            String s = publicUrl.toString();
            return s.endsWith("/") ? s.substring(0, s.length() - 1) : s;
        }
        String host = request.getHeader("Host");
        String scheme = request.isSecure() || forwardedHttps ? "https" : "http";
        return scheme + "://" + (host == null || host.isBlank() ? request.getServerName() + ":" + request.getServerPort() : host);
    }

    /** Every page's card: the headline, each realm's count, the busiest world's realm's image. */
    static Card card(List<MapSettings.Realm> realms, List<Map<String, Object>> listing) {
        return new Card(HEADLINE, counts(realms, listing), busiest(realms, listing));
    }

    /**
     * The realm of the world with the most players now, the first in the listing's order (the realms', then each
     * realm's worlds') among equals; the first realm while no world's count is known, null for none.
     */
    static @Nullable String busiest(List<MapSettings.Realm> realms, List<Map<String, Object>> listing) {
        String best = null;
        int most = -1;
        for (Map<String, Object> w : listing) {
            if (w.get("players") instanceof Integer n && n > most && w.get("realm") instanceof String r) {
                most = n;
                best = r;
            }
        }
        return best != null ? best : realms.isEmpty() ? null : realms.getFirst().key();
    }

    /** Each realm's online count, "Kimchi: 12 online · Radium: 3 online", the realms with none known left out; null for none. */
    private static @Nullable String counts(List<MapSettings.Realm> realms, List<Map<String, Object>> listing) {
        List<String> out = new ArrayList<>();
        for (MapSettings.Realm r : realms) {
            String c = realmCount(r.key(), listing);
            if (c != null) {
                out.add(r.name() + ": " + c);
            }
        }
        return out.isEmpty() ? null : String.join(" · ", out);
    }

    /** "12 online" over the realm's worlds whose counts are known; null for none. */
    private static @Nullable String realmCount(String realm, List<Map<String, Object>> listing) {
        Integer sum = null;
        for (Map<String, Object> w : listing) {
            if (realm.equals(w.get("realm")) && w.get("players") instanceof Integer n) {
                sum = (sum == null ? 0 : sum) + n;
            }
        }
        return sum == null ? null : sum + " online";
    }
}
