package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.store.AccountRows;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.IpSanctions;
import fastrsc.server.net.ClientAddresses;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.SanctionReach;
import fastrsc.server.staff.StaffRules;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.LongSupplier;
import java.util.regex.Pattern;

/**
 * The deployment's IP bans and IP mutes for the staff pages ({@code ip_sanctions}, D-ip-sanctions-shared): those held
 * read, and a host banned or muted, or its ban or mute lifted, as {@code ::ipban} and {@code ::ipmute} do
 * (SuperModerator.java:499-594, :601-677), for a staff member whose group holds
 * {@link StaffRules.Capability#IP_SANCTIONS} under the deployment's rules; below it refused
 * ({@link Accounts.Refusal#FORBIDDEN}). A read is a staff read ({@link StaffReads#ipSanctions}). A change is the store's
 * as a world's is ({@link IpSanctions#set}): the kind's version bumped, a staff row by the staff member with the session
 * and the address, and an order every running world applies at its next tick boundary.
 */
public final class IpBans {

    /** A host held, null to those who may not see addresses: -1 for good, else its end in wall ms. */
    public record Held(String host, long until) {}

    /** The hosts banned and muted, each in host order. */
    public record Lists(List<Held> bans, List<Held> mutes) {}

    /**
     * A host banned or muted: the host, its end (-1 for good, 0 lifted, else wall ms), the account it was found by (or
     * null), and whether the staff member may see the host, an address ({@link StaffRules.Capability#SEE_PRIVATE}).
     */
    public record Sanctioned(String host, long until, String account, boolean shown) {}

    /** StringUtil.java:234-248, as {@code ::ipban} tests its argument (SuperModerator.java:510). */
    private static final Pattern IPV4 = Pattern.compile("^(([01]?\\d\\d?|2[0-4]\\d|25[0-5])\\.){3}([01]?\\d\\d?|2[0-4]\\d|25[0-5])$");
    private static final Pattern IPV6 = Pattern.compile("^(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}$");
    private static final Pattern IPV6_COMPRESSED = Pattern.compile(
            "^((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)::((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)$");
    private static final int MAX_FIELD = 128;

    private final Accounts accounts;
    private final Database db;
    private final CacheKeys keys;
    private final LongSupplier clock;

    IpBans(Accounts accounts, Database db, CacheKeys keys, LongSupplier clock) {
        this.accounts = accounts;
        this.db = db;
        this.keys = keys;
        this.clock = clock;
    }

    /** The hosts held now, for {@code staff}. */
    public Lists lists(StaffActor staff) {
        return accounts.staffReads().ipSanctions(staff, clock.getAsLong());
    }

    /**
     * {@code target}, an IP address or an account's name, banned ({@code mute} false) or muted for {@code minutes}, -1 for
     * good, 0 lifting it, by {@code staff}, with the commands' rules: below Admin, where the rules give the capability, no
     * lift, none for good and none past a day (SuperModerator.java:540-553, :644-655). An account's name stands for the
     * address its most recent character last logged in from, or was made from as {@code resolveIpFromUsername} chooses
     * (:287-309): none for no such account or character, nor a webclient-only one. A staff member of a rank at or above the
     * staff member's is refused, online or not (:555-558, :657-660); a ban kicks the account named where it plays, as the
     * command kicks its target online (:561-575). 127.0.0.1 is never held, as the packet filter refuses it
     * (RSCPacketFilter.java:198-205); nor, as on the worlds, an address that names no host (0.0.0.0) or, under
     * {@code public_clients_only}, one not public ({@link ClientAddresses#relatable}),
     * a deliberate deviation (design §2, D-related-addresses).
     * A host is held by its key ({@link ClientAddresses#sanctionKey}), an IPv6 one by its /56,
     * a deliberate deviation (design §2, D-ipv6-sanction-prefix).
     * Below Admin a host held past what they may give is neither lifted nor shortened ({@link SanctionReach}), and a ban for good needs a fresh sign-in, as a user's does; an address found by an
     * account's name is answered only to those who see addresses. A lifted mute
     * lifts every mute of the accounts last logged in from the host ({@code unmutePlayersByLoginIp}, :669), and each world
     * lifts its players online from it (U109).
     */
    public Sanctioned set(StaffActor staff, boolean mute, String target, long asked, String reason) {
        String noun = mute ? "mute" : "ban";
        String t = target == null ? "" : target.strip();
        if (t.isEmpty()) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "You must enter an IP address or username to " + noun + ".");
        }
        long minutes = Users.length(asked, "IP " + noun);
        String why = reason == null ? "" : reason.strip();
        if (why.length() > MAX_FIELD) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a reason is at most " + MAX_FIELD + " characters");
        }
        long now = clock.getAsLong();
        List<Message> after = new ArrayList<>();
        Sanctioned out = db.tx(c -> {
            after.clear();
            StaffRules.Capability needs = StaffRules.Capability.IP_SANCTIONS;
            StaffRules rules = StaffRuleRows.read(c);
            if (!rules.allows(staff.group(), needs)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not " + needs.key());
            }
            if (!isAdmin(staff.group())) {
                if (minutes == 0) {
                    throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to un" + noun + " users.");
                }
                if (minutes == -1) {
                    throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to permanently " + noun + " users.");
                }
                if (minutes > 1440) {
                    throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to " + noun + " for more than a day.");
                }
            }
            String host;
            Found found = null;
            if (IPV4.matcher(t).matches() || IPV6.matcher(t).matches() || IPV6_COMPRESSED.matcher(t).matches()) {
                host = t;
            } else if (t.indexOf('/') >= 0 || t.indexOf(':') >= 0) {
                // An address in another form, no account's name (D-ipv6-sanction-prefix): a prefix at most the /56 a hold covers.
                host = address(t, noun);
            } else {
                found = found(c, t.replace('.', ' '), accounts.publicOnly());
                host = found.host();
                // Tested on the stored rank whether or not the account is online, where the command tests a target online
                // on its world alone (SuperModerator.java:555-558, :657-660).
                if (found.rank() != StaffRules.USER && staff.group() >= found.rank()) {
                    throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You can not " + noun + " a staff member of equal or greater rank.");
                }
            }
            if (ClientAddresses.canonical(host) != null && ClientAddresses.canonical(host).equals("127.0.0.1")) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "127.0.0.1 is never IP " + (mute ? "muted" : "banned"));
            }
            if (!ClientAddresses.relatable(host, accounts.publicOnly())) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, host + " is never IP " + (mute ? "muted" : "banned") + ": "
                        + (ClientAddresses.relatable(host, false) ? "not a public address" : "it names no host"));
            }
            host = ClientAddresses.sanctionKey(host);
            if (!mute && minutes == -1) {
                Users.steppedUp(staff, now);
            }
            long until = minutes == -1 || minutes == 0 ? minutes : Users.plus(now, minutes);
            boolean shown = found == null || rules.allows(staff.group(), StaffRules.Capability.SEE_PRIVATE);
            SanctionReach.Kind kind = mute ? SanctionReach.Kind.IP_MUTE : SanctionReach.Kind.IP_BAN;
            if (SanctionReach.refused(kind, staff.group(), stored(c, mute, host), until == 0 ? now : until, now)) {
                throw new Accounts.Refused(Accounts.Refusal.IN_FORCE, SanctionReach.line(shown ? "IP " + host : found.name() + "'s last address", kind));
            }
            StaffOrder.IpSanctioned o = IpSanctions.set(c, mute, host, until, 0);
            accounts.within(c, after, IpSanctions.order(o));
            Map<String, Object> d = new LinkedHashMap<>();
            d.put("ip", host);
            d.put("minutes", minutes);
            d.put("until_ms", until);
            if (!why.isEmpty()) {
                d.put("reason", why);
            }
            d.put("session", staff.session());
            d.put("peer", staff.peer());
            AccountRows.staffRow(c, 0, found == null ? null : found.account(), staff.name(), staff.issuerAccount(), staff.userId(),
                    found == null ? null : found.user(), mute ? "ipmute" : "ipban", Json.write(d));
            if (!mute && minutes != 0 && found != null && found.online()) {
                AccountRows.change(c, new CharacterStore.AccountChange(found.name(), null, null, List.of(), true, staff.name(), "kick", null, null),
                        0, keys, m -> accounts.within(c, after, m), null);
            }
            if (mute && minutes == 0) {
                for (String name : lastLoggedInFrom(c, host)) {
                    AccountRows.change(c, new CharacterStore.AccountChange(name, null, null, List.of(
                            new CharacterStore.KeyChange("mute_expires", "0", CharacterStore.KeyMode.UPDATE_KEEPING_TYPE, null),
                            new CharacterStore.KeyChange("global_mute", "0", CharacterStore.KeyMode.UPDATE_KEEPING_TYPE, null)), false,
                            staff.name(), "unmute by IP", null, null), 0, keys, m -> accounts.within(c, after, m), null);
                }
            }
            return new Sanctioned(host, until, found == null ? null : found.name(), shown);
        });
        accounts.flush(after);
        return out;
    }

    /**
     * {@code t}, an address with a port, in brackets, or with a prefix: an IPv6 prefix of /56 or longer, which the /56 a
     * hold covers takes in; anything else refused, saying why.
     */
    private static String address(String t, String noun) {
        int slash = t.lastIndexOf('/');
        if (slash >= 0) {
            String bits = t.substring(slash + 1);
            if (t.indexOf(':') < 0) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "An IPv4 " + noun + " holds one address: " + t + " names a range.");
            }
            if (!bits.matches("[0-9]{1,3}") || Integer.parseInt(bits) < 56 || Integer.parseInt(bits) > 128) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "An IPv6 " + noun + " holds the /56 an address is in: " + t
                        + " names a wider range, or no prefix.");
            }
        }
        if (ClientAddresses.canonical(t) == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, t + " is not an IP address or a username.");
        }
        return t;
    }

    /** The host's stored end of the kind: -1 for good, 0 for none. */
    private static long stored(Connection c, boolean mute, String host) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND host = ?")) {
            p.setString(1, mute ? "mute" : "ban");
            p.setString(2, host);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? rs.getLong(1) : 0;
            }
        }
    }

    /** An account found by its name: the address it stands for, its user's rank, and whether a world holds it. */
    private record Found(long account, long user, String name, String host, int rank, boolean online) {}

    private static Found found(Connection c, String name, boolean publicOnly) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.user_id, a.username, u.rank, EXISTS (SELECT 1 FROM sessions s"
                + " WHERE s.account_id = a.id AND s.world IS NOT NULL), ch.last_ip, ch.creation_ip FROM accounts a JOIN users u"
                + " ON u.id = a.user_id JOIN LATERAL (SELECT * FROM characters x WHERE x.account_id = a.id ORDER BY x.last_login_ws DESC,"
                + " x.id LIMIT 1) ch ON true WHERE lower(a.username) = lower(?)")) {
            p.setString(1, name);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "No player found with the username " + name + ".");
                }
                String host = resolve(rs.getString(6), rs.getString(7), publicOnly);
                if (host == null) {
                    throw new Accounts.Refused(Accounts.Refusal.RULES, rs.getString(3) + " was a webclient-only player.");
                }
                return new Found(rs.getLong(1), rs.getLong(2), rs.getString(3), host, rs.getInt(4), rs.getBoolean(5));
            }
        }
    }

    /** {@code resolveIpFromUsername}'s choice (SuperModerator.java:287-309): null for a webclient-only character. */
    static String resolve(String loginIp, String creationIp, boolean publicOnly) {
        List<String> a = Users.addresses(loginIp, creationIp, publicOnly);
        return a.isEmpty() ? null : a.getFirst();
    }

    /**
     * The accounts one of whose characters, in any realm, last logged in from {@code host} (MySqlQueries.java:170-173), or
     * from any address its hold held ({@link ClientAddresses#held}), an IPv6 one's /56,
     * a deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    private static List<String> lastLoggedInFrom(Connection c, String host) throws SQLException {
        List<String> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT DISTINCT a.id, a.username FROM characters ch JOIN accounts a"
                + " ON a.id = ch.account_id WHERE ch.last_ip = ANY (?) ORDER BY a.id")) {
            p.setArray(1, c.createArrayOf("text", ClientAddresses.held(host).toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getString(2));
                }
            }
        }
        return out;
    }

    /** Upstream's {@code isAdmin}: Admin and Owner (Player.java:1998-2000). */
    private static boolean isAdmin(int group) {
        return group == StaffRules.OWNER || group == StaffRules.ADMIN;
    }
}
