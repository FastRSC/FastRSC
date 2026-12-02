package fastrsc.backbone.admin;

import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * What one staff member may see of what a read found, decided here and nowhere else: every value a {@link StaffReads}
 * read returns that could hold an address or a private message passes through one of these methods, so no page or
 * route built on the reads can show one to a group the deployment's rules ({@link StaffRuleRows}) keep it from.
 *
 * <ul>
 *   <li>An address field ({@link #ip}) is null below {@link Capability#SEE_PRIVATE}.</li>
 *   <li>A record's detail ({@link #detail}) loses, below it, every key that names an address ({@code ip}, {@code peer},
 *       any key ending {@code _ip}) at any depth, and every address written in its text is masked: upstream's staff
 *       rows write some into their {@code extra} (SuperModerator.java:664, :673).</li>
 *   <li>A game log line ({@link #line}) is seen by its kind's capability: public and global chat and the live feed by
 *       {@link Capability#LOGS_CHAT}, private messages by {@link Capability#SEE_PRIVATE}, trades, generic lines and drops
 *       by {@link Capability#LOGS_PLAY}. Global chat is logged as a private message to {@code Global$}
 *       (World.java:1087).</li>
 * </ul>
 */
final class StaffView {

    /** The receiver global chat's lines are logged to, which no character can be named ({@code $} is no name's). */
    static final String GLOBAL = "Global$";
    static final String MASK = "[ip]";
    /** Four dotted numbers, not inside a longer dotted run of digits: a period after the address ends a sentence. */
    private static final Pattern IPV4 = Pattern.compile("(?<![0-9]|[0-9]\\.)(?:\\d{1,3}\\.){3}\\d{1,3}(?![0-9]|\\.[0-9])");
    /**
     * An IPv6 address written out (three to seven colons), compressed after at least one group, or compressed at its
     * start ({@code ::1}, {@code ::ffff:a09:909}).
     */
    private static final Pattern IPV6 = Pattern.compile("(?i)(?<![0-9a-f:])(?:(?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}"
            + "|(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,5})?|::[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6})(?![0-9a-f:])");

    private final StaffRules rules;
    private final StaffActor actor;
    private final boolean ips;

    StaffView(StaffRules rules, StaffActor actor) {
        this.rules = rules;
        this.actor = actor;
        this.ips = rules.allows(actor.group(), Capability.SEE_PRIVATE);
    }

    StaffRules rules() {
        return rules;
    }

    boolean allows(Capability c) {
        return rules.allows(actor.group(), c);
    }

    /** Whether addresses are shown. */
    boolean ips() {
        return ips;
    }

    /** {@code ip} where addresses are shown, else null. */
    String ip(String ip) {
        return ips ? ip : null;
    }

    /** {@code text} with every address in it masked where addresses are not shown. */
    String text(String text) {
        if (ips || text == null) {
            return text;
        }
        return IPV6.matcher(IPV4.matcher(text).replaceAll(MASK)).replaceAll(MASK);
    }

    /** A record's detail as this staff member may see it: a new map, the original untouched. */
    Map<String, Object> detail(Map<String, Object> detail) {
        if (detail == null) {
            return null;
        }
        Map<String, Object> out = new LinkedHashMap<>();
        for (Map.Entry<String, Object> e : detail.entrySet()) {
            if (!ips && address(e.getKey())) {
                continue;
            }
            out.put(e.getKey(), value(e.getValue()));
        }
        return out;
    }

    @SuppressWarnings("unchecked")
    private Object value(Object v) {
        if (v instanceof Map<?, ?> m) {
            return detail((Map<String, Object>) m);
        }
        if (v instanceof List<?> l) {
            List<Object> out = new ArrayList<>(l.size());
            for (Object x : l) {
                out.add(value(x));
            }
            return out;
        }
        if (v instanceof String s) {
            return text(s);
        }
        return v;
    }

    /** Keys that name an address or a device beside the {@code ip} ones: the login history's ({@link LoginHistoryReads#ADMIN_FIELDS}). */
    private static final java.util.Set<String> DEVICE = java.util.Set.of("port", "forwardedfor", "forwarded_for", "clientuid", "client_uid");

    /** Whether a detail's key names an address or a device. */
    static boolean address(String key) {
        String k = key.toLowerCase(java.util.Locale.ROOT);
        return k.equals("ip") || k.equals("peer") || k.endsWith("_ip") || k.endsWith("ip_address") || DEVICE.contains(k);
    }

    /** Whether a game log line of {@code kind} with {@code detail} is this staff member's to see. */
    boolean line(String kind, Map<String, Object> detail) {
        return switch (kind) {
            case "chat", "live_feed" -> allows(Capability.LOGS_CHAT);
            case "private" -> global(detail) ? allows(Capability.LOGS_CHAT) : allows(Capability.SEE_PRIVATE);
            case "trade", "generic", "drop" -> allows(Capability.LOGS_PLAY);
            default -> false;
        };
    }

    static boolean global(Map<String, Object> detail) {
        return detail != null && GLOBAL.equals(detail.get("receiver"));
    }

    /** Refuses ({@link Accounts.Refusal#FORBIDDEN}) unless this staff member holds {@code c}. */
    void require(Capability c) {
        if (!allows(c)) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, actor.name() + "'s group (" + actor.group() + ") may not " + c.key());
        }
    }
}
