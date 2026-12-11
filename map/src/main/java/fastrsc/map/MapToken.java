package fastrsc.map;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;

/**
 * A map link's token (docs/2026-11-24-world-map.md §7.2): who the website says the link's page is, signed by a key of
 * {@code map_token_keys}, {@code m1.<key id>.<payload>.<HMAC-SHA256>}, base64url without padding, the payload a JSON
 * object. Nothing in it opens a game login.
 *
 * @param realm the realm whose worlds it is good for
 * @param audience who the page is
 * @param login the account it is signed in as, folded as {@link ChatLine#name} folds a name; null for {@link
 *     Audience#PUBLIC} and {@link Audience#SITE}
 * @param characters the account's characters in the realm, as their names go; none for the public and the site
 * @param group a staff token's group, else -1
 * @param chat whether a staff token reads the public, global and clan lines
 * @param pms whether a staff token reads the private lines
 * @param details whether a staff token reads each player's holdings
 * @param follows the characters a staff token may follow live ({@link MapHub#follow}): {@code "*"} for any
 * @param control the characters the link may play ({@code ctl}, §7.8), as their names go: an owner's its characters in
 *     the realm, a staff member's their own; none for the public, the site, a session that could not be checked and a
 *     banned user. A deliberate deviation (design §2, D-map-control).
 * @param session the website session it was minted for, by the key the worlds are told of its end and its changes by
 *     ({@code fastrsc.server.social.MapSession#key}); null for the public's and the site's
 * @param checkedMs when the website last had that session answered for, epoch ms; 0 for none
 * @param expires when it lapses, epoch seconds
 */
public record MapToken(
        String realm,
        Audience audience,
        @Nullable String login,
        List<String> characters,
        int group,
        boolean chat,
        boolean pms,
        boolean details,
        List<String> follows,
        List<String> control,
        @Nullable String session,
        long checkedMs,
        long expires) {

    /** The audiences a token names. */
    public enum Audience {
        PUBLIC("public"),
        OWNER("owner"),
        STAFF("staff"),
        SITE("site");

        public final String wire;

        Audience(String wire) {
            this.wire = wire;
        }

        static Audience of(String wire) {
            for (Audience a : values()) {
                if (a.wire.equals(wire)) {
                    return a;
                }
            }
            throw new Refused("no audience " + wire);
        }
    }

    /** A token's lifetime, seconds. */
    public static final int LIFETIME_S = 120;

    /**
     * How far a world's clock may be behind the website's: a token lapsing more than {@link #LIFETIME_S} and this from the
     * world's now was not minted by the website, and is refused.
     */
    public static final int SKEW_S = 30;

    /** The prefix of every token of this format. */
    public static final String PREFIX = "m1.";

    /** The longest token read. */
    public static final int MAX_LENGTH = 8192;

    /** A key's length, bytes. */
    public static final int KEY_BYTES = 32;

    public MapToken {
        characters = List.copyOf(characters);
        follows = List.copyOf(follows);
        control = List.copyOf(control);
    }

    /** A token that controls nothing. */
    public MapToken(String realm, Audience audience, @Nullable String login, List<String> characters, int group, boolean chat,
            boolean pms, boolean details, List<String> follows, @Nullable String session, long checkedMs, long expires) {
        this(realm, audience, login, characters, group, chat, pms, details, follows, List.of(), session, checkedMs, expires);
    }

    /** Whether the link may play {@code name}: {@link #control} names it, as {@link ChatLine#name} folds a name. */
    public boolean mayControl(String name) {
        String folded = ChatLine.name(name);
        for (String c : control) {
            if (ChatLine.name(c).equals(folded)) {
                return true;
            }
        }
        return false;
    }

    /** A token not taken: its reason, which a link's ERROR names. */
    public static final class Refused extends RuntimeException {
        public Refused(String message) {
            super(message);
        }
    }

    /** Whether {@code token} is shaped as a map token, unread: a session token never is. */
    public static boolean shaped(String token) {
        return token.startsWith(PREFIX);
    }

    /** {@code t} signed by key {@code keyId}, {@code key} its bytes. */
    public static String sign(MapToken t, long keyId, byte[] key, ObjectMapper mapper) {
        Map<String, Object> p = new LinkedHashMap<>();
        p.put("r", t.realm);
        p.put("a", t.audience.wire);
        if (t.login != null) {
            p.put("l", t.login);
        }
        if (!t.characters.isEmpty()) {
            p.put("c", t.characters);
        }
        if (t.audience == Audience.STAFF) {
            p.put("g", t.group);
            p.put("rd", List.of(t.chat, t.pms, t.details));
            if (!t.follows.isEmpty()) {
                p.put("f", t.follows);
            }
        }
        if (!t.control.isEmpty()) {
            p.put("ctl", t.control);
        }
        if (t.session != null) {
            p.put("s", t.session);
            p.put("k", t.checkedMs);
        }
        p.put("e", t.expires);
        String head = PREFIX + keyId + "." + b64(mapper.writeValueAsBytes(p));
        return head + "." + b64(mac(key, head));
    }

    /** What reads a token: the key of an id, null for one it does not know. */
    public interface Keys {
        byte @Nullable [] key(long id);
    }

    /**
     * {@code token} read: signed by a key {@code keys} has, of {@code realm}, not lapsed at {@code nowS}, and lapsing no
     * later than {@link #LIFETIME_S} and {@link #SKEW_S} after it; else {@link Refused}.
     */
    public static MapToken verify(String token, String realm, long nowS, Keys keys, ObjectMapper mapper) {
        if (token.length() > MAX_LENGTH || !shaped(token)) {
            throw new Refused("not a map token");
        }
        int dot1 = token.indexOf('.', PREFIX.length());
        int dot2 = dot1 < 0 ? -1 : token.indexOf('.', dot1 + 1);
        if (dot2 < 0 || token.indexOf('.', dot2 + 1) >= 0) {
            throw new Refused("not a map token");
        }
        long keyId;
        try {
            keyId = Long.parseLong(token.substring(PREFIX.length(), dot1));
        } catch (NumberFormatException e) {
            throw new Refused("not a map token");
        }
        byte[] key = keys.key(keyId);
        if (key == null) {
            throw new Refused("the token's key is unknown: ask the website for another");
        }
        byte[] given;
        byte[] payload;
        try {
            given = Base64.getUrlDecoder().decode(token.substring(dot2 + 1));
            payload = Base64.getUrlDecoder().decode(token.substring(dot1 + 1, dot2));
        } catch (IllegalArgumentException e) {
            throw new Refused("not a map token");
        }
        if (!MessageDigest.isEqual(given, mac(key, token.substring(0, dot2)))) {
            throw new Refused("the token's signature does not hold");
        }
        JsonNode p;
        try {
            p = mapper.readTree(payload);
        } catch (RuntimeException e) {
            throw new Refused("not a map token");
        }
        MapToken t = new MapToken(
                p.path("r").asString(""),
                Audience.of(p.path("a").asString("")),
                p.hasNonNull("l") ? p.get("l").asString() : null,
                strings(p.path("c")),
                p.path("g").asInt(-1),
                p.path("rd").path(0).asBoolean(false),
                p.path("rd").path(1).asBoolean(false),
                p.path("rd").path(2).asBoolean(false),
                strings(p.path("f")),
                strings(p.path("ctl")),
                p.hasNonNull("s") ? p.get("s").asString() : null,
                p.path("k").asLong(0),
                p.path("e").asLong(0));
        if (!t.realm.equals(realm)) {
            throw new Refused("the token is another realm's");
        }
        if (t.expires < nowS) {
            throw new Refused("the token has lapsed: ask the website for another");
        }
        if (t.expires > nowS + LIFETIME_S + SKEW_S) {
            throw new Refused("the token lapses too late: no token lasts more than " + LIFETIME_S + " s");
        }
        if ((t.audience == Audience.OWNER || t.audience == Audience.STAFF) == (t.login == null)) {
            throw new Refused("not a map token");
        }
        if (!t.control.isEmpty() && t.session == null) {
            throw new Refused("not a map token");
        }
        return t;
    }

    /** Whether a staff token may follow {@code name} live. */
    public boolean mayFollow(String name) {
        if (audience != Audience.STAFF) {
            return false;
        }
        String folded = ChatLine.name(name);
        for (String f : follows) {
            if (f.equals("*") || ChatLine.name(f).equals(folded)) {
                return true;
            }
        }
        return false;
    }

    private static List<String> strings(JsonNode a) {
        List<String> out = new ArrayList<>();
        if (a.isArray()) {
            for (JsonNode n : a) {
                out.add(n.asString());
            }
        }
        return out;
    }

    private static String b64(byte[] b) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(b);
    }

    private static byte[] mac(byte[] key, String signed) {
        try {
            Mac m = Mac.getInstance("HmacSHA256");
            m.init(new SecretKeySpec(key, "HmacSHA256"));
            return m.doFinal(signed.getBytes(StandardCharsets.UTF_8));
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }
}
