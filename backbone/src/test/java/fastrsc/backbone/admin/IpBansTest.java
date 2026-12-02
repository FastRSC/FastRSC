package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffRules;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;
import org.junit.jupiter.api.io.TempDir;

/** The IP bans and IP mutes as the staff pages read and change them ({@link IpBans}). */
class IpBansTest {

    private static final long NOW = AccountsTest.NOW;

    @TempDir
    Path dir;
    private String url;
    private Deployment deployment;
    private Accounts accounts;
    private IpBans ips;
    private final List<AutoCloseable> open = new ArrayList<>();

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "ip bans test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, null, dir);
        ips = accounts.ipBans();
    }

    @AfterEach
    void down() throws Exception {
        for (AutoCloseable c : open.reversed()) {
            c.close();
        }
        deployment.close();
    }

    private StaffActor staff(String name, int group) {
        accounts.create(name, "hunter22", "0.0.0.0");
        accounts.setGroup(name, Integer.toString(group), group == StaffRules.OWNER);
        long user = Pg.one(url, "SELECT user_id FROM accounts WHERE username = '" + name + "'");
        return new StaffActor(0, user, name, group, "s-" + name, "10.0.0.1", "discord", NOW);
    }

    /** {@code name} logged in on world {@code world}, its character's login IP {@code ip}. */
    private void online(int world, String name, String ip) {
        WorldNode node = deployment.register(world, "World " + world, Fixtures.AUTHENTIC, false);
        PgCharacterStore s = new PgCharacterStore(node, Fixtures.defaults(), 1);
        CharacterRow row = s.claim(s.load(name).join().orElseThrow()).join().orElseThrow();
        open.add(node);
        open.add(s);
        open.add(() -> s.release(row.id()).join());
        ip(name, ip, "10.9.9.9");
    }

    private void ip(String account, String login, String creation) {
        Pg.exec(url, "UPDATE characters c SET last_ip = '" + login + "', creation_ip = '" + creation + "' FROM accounts a"
                + " WHERE a.id = c.account_id AND a.username = '" + account + "'");
    }

    private List<String> query(String sql) throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
            int n = rs.getMetaData().getColumnCount();
            while (rs.next()) {
                List<String> row = new ArrayList<>();
                for (int i = 1; i <= n; i++) {
                    row.add(String.valueOf(rs.getObject(i)));
                }
                out.add(String.join(" ", row));
            }
            c.commit();
        }
        return out;
    }

    /** The orders the bus holds: each IP sanction's kind, host, end, list change and version; each kick's account. */
    private List<String> orders() throws Exception {
        List<String> out = new ArrayList<>();
        try (Connection c = deployment.db().connection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT body FROM bus_messages WHERE kind = " + Wire.STAFF + " ORDER BY id")) {
            while (rs.next()) {
                switch (Wire.staff(rs.getBytes(1)).order()) {
                    case StaffOrder.IpSanctioned i -> out.add((i.mute() ? "mute " : "ban ") + i.host() + " " + i.until() + " " + i.list() + " v"
                            + i.version() + " w" + i.world());
                    case StaffOrder.AccountChanged a when a.kick() && a.heldWorld() != 0 -> out.add("kick " + a.state().username());
                    default -> {}
                }
            }
            c.commit();
        }
        return out;
    }

    private static String refused(Accounts.Refusal kind, Executable e) {
        Accounts.Refused r = assertThrows(Accounts.Refused.class, e);
        assertEquals(kind, r.kind(), r.getMessage());
        return r.getMessage();
    }

    /**
     * {@code ::ipban}'s rules and effect: the capability (Super Moderator's), below Admin no lift, none for good and none
     * past a day; the host held until its end, the list kept for good changed by a ban for good and its lift, every world
     * told, a staff row each; the read shows those held.
     */
    @Test
    void an_ip_ban_follows_the_commands_rules() throws Exception {
        StaffActor mod = staff("Heron", StaffRules.MOD);
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        StaffActor admin = staff("Owl", StaffRules.ADMIN);
        refused(Accounts.Refusal.FORBIDDEN, () -> ips.set(mod, false, "10.1.1.1", 60, ""));
        refused(Accounts.Refusal.FORBIDDEN, () -> ips.lists(mod));
        assertEquals("You are not allowed to unban users.", refused(Accounts.Refusal.FORBIDDEN, () -> ips.set(smod, false, "10.1.1.1", 0, "")));
        assertEquals("You are not allowed to permanently mute users.",
                refused(Accounts.Refusal.FORBIDDEN, () -> ips.set(smod, true, "10.1.1.1", -1, "")));
        assertEquals("You are not allowed to ban for more than a day.",
                refused(Accounts.Refusal.FORBIDDEN, () -> ips.set(smod, false, "10.1.1.1", 1441, "")));
        refused(Accounts.Refusal.RULES, () -> ips.set(smod, false, "127.0.0.1", 60, ""));

        assertEquals(new IpBans.Sanctioned("10.1.1.1", NOW + 3_600_000L, null, true), ips.set(smod, false, "10.1.1.1", 60, "spam"));
        assertEquals(new IpBans.Sanctioned("10.2.2.2", -1, null, true), ips.set(admin, false, "10.2.2.2", -1, ""));
        assertEquals(new IpBans.Sanctioned("10.4.4.4", NOW + 600_000L, null, true), ips.set(smod, true, "10.4.4.4", 10, ""));
        assertEquals(new IpBans.Lists(List.of(new IpBans.Held("10.1.1.1", NOW + 3_600_000L), new IpBans.Held("10.2.2.2", -1)),
                List.of(new IpBans.Held("10.4.4.4", NOW + 600_000L))), ips.lists(admin));
        assertEquals(List.of("10.2.2.2"), query("SELECT host FROM ip_sanction_list WHERE kind = 'ban'"));
        assertEquals(new IpBans.Sanctioned("10.2.2.2", 0, null, true), ips.set(admin, false, "10.2.2.2", 0, ""));
        assertEquals(List.of(), query("SELECT host FROM ip_sanction_list"));
        assertEquals(List.of("ban 10.1.1.1 " + (NOW + 3_600_000L) + " UNTOUCHED v1 w0", "ban 10.2.2.2 -1 ADDED v2 w0",
                "mute 10.4.4.4 " + (NOW + 600_000L) + " UNTOUCHED v1 w0", "ban 10.2.2.2 0 REMOVED v3 w0"), orders());
        assertEquals(List.of("ipban Kestrel 10.1.1.1 spam s-Kestrel", "ipban Owl 10.2.2.2 null s-Owl", "ipmute Kestrel 10.4.4.4 null s-Kestrel",
                "ipban Owl 10.2.2.2 null s-Owl"), query("SELECT action, issuer, detail ->> 'ip', detail ->> 'reason', detail ->> 'session'"
                        + " FROM staff_actions WHERE action IN ('ipban', 'ipmute') ORDER BY id"));

        // A host banned for a while and then for good is listed, so a reload holds it still, where upstream leaves it off
        // the file (RSCPacketFilter.java:212): a deliberate deviation (design §2, D-sanction-reach).
        ips.set(admin, false, "10.1.1.1", -1, "");
        assertEquals(List.of("10.1.1.1"), query("SELECT host FROM ip_sanction_list"));
        assertEquals("ban 10.1.1.1 -1 ADDED v4 w0", orders().getLast());
    }

    /**
     * An account's name stands for its address: its login IP, or its creation IP where it never logged in; a
     * webclient-only one and no such account refused. A ban kicks the account where it plays; staff at or above the staff
     * member's rank, online, refused. A mute's lift lifts the mutes of the accounts last logged in from the host.
     */
    @Test
    void an_accounts_name_stands_for_its_address() throws Exception {
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        StaffActor admin = staff("Owl", StaffRules.ADMIN);
        accounts.create("Rex", "hunter22", "0.0.0.0");
        accounts.create("Wolf", "hunter22", "0.0.0.0");
        accounts.create("Far", "hunter22", "0.0.0.0");
        accounts.create("Boss", "hunter22", "0.0.0.0");
        accounts.setGroup("Boss", Integer.toString(StaffRules.SUPER_MOD), false);
        online(1, "Rex", "10.2.2.2");
        online(2, "Boss", "10.5.5.5");
        ip("Wolf", "0.0.0.0", "10.3.3.3");
        ip("Far", "0.0.0.0", "127.0.0.1");

        assertEquals(new IpBans.Sanctioned("10.2.2.2", NOW + 3_600_000L, "Rex", false), ips.set(smod, false, "rex", 60, ""));
        assertEquals(List.of("ban 10.2.2.2 " + (NOW + 3_600_000L) + " UNTOUCHED v1 w0", "kick Rex"), orders());
        assertEquals(new IpBans.Sanctioned("10.3.3.3", NOW + 3_600_000L, "Wolf", false), ips.set(smod, true, "Wolf", 60, ""));
        assertEquals("Far was a webclient-only player.", refused(Accounts.Refusal.RULES, () -> ips.set(smod, false, "Far", 60, "")));
        assertEquals("No player found with the username Nobody.", refused(Accounts.Refusal.NOT_FOUND, () -> ips.set(smod, false, "Nobody", 60, "")));
        assertEquals("You can not ban a staff member of equal or greater rank.",
                refused(Accounts.Refusal.FORBIDDEN, () -> ips.set(smod, false, "Boss", 60, "")));
        accounts.create("Kite", "hunter22", "0.0.0.0");
        accounts.setGroup("Kite", Integer.toString(StaffRules.SUPER_MOD), false);
        ip("Kite", "10.6.6.6", "10.6.6.6");
        assertEquals("You can not mute a staff member of equal or greater rank.",
                refused(Accounts.Refusal.FORBIDDEN, () -> ips.set(smod, true, "Kite", 60, "")), "offline too, on the stored rank");
        assertEquals(new IpBans.Sanctioned("10.6.6.6", NOW + 3_600_000L, "Kite", true), ips.set(admin, true, "Kite", 60, ""),
                "an Admin sees the address");


        accounts.mute("Rex", 60, false);
        ips.set(admin, true, "10.2.2.2", 0, "");
        assertEquals(List.of("0"), query("SELECT k.v FROM accounts a JOIN users u ON u.id = a.user_id, unnest(u.cache_key, u.cache_value)"
                + " k(k, v) JOIN cache_keys n ON n.id = k.k WHERE n.name = 'mute_expires' AND a.username = 'Rex'"));
    }

    /**
     * Below Admin a host held past what they may give is not shortened, a lift being refused already: a Super Moderator
     * does not turn an Admin's IP ban for good into one of a minute, a deliberate deviation (design §2, D-sanction-reach).
     * A ban for good needs a fresh sign-in; a length past ten years is one for good.
     */
    @Test
    void a_longer_ip_sanction_is_never_shortened_below_admin() throws Exception {
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        StaffActor admin = staff("Owl", StaffRules.ADMIN);
        StaffActor password = new StaffActor(0, admin.userId(), "Owl", StaffRules.ADMIN, "s-Owl", "10.0.0.1");
        assertEquals("sign in again to do this", refused(Accounts.Refusal.STEP_UP, () -> ips.set(password, false, "10.1.1.1", -1, "")));
        assertEquals(-1, ips.set(password, true, "10.1.1.1", Long.MAX_VALUE, "").until(), "a mute for good needs none");
        refused(Accounts.Refusal.STEP_UP, () -> ips.set(password, false, "10.1.1.1", Users.FOR_GOOD_PAST + 1, ""));
        ips.set(admin, false, "10.1.1.1", -1, "");
        assertEquals("IP 10.1.1.1 has a longer ban in force.", refused(Accounts.Refusal.IN_FORCE, () -> ips.set(smod, false, "10.1.1.1", 1, "")));
        assertEquals("IP 10.1.1.1 has a longer mute in force.", refused(Accounts.Refusal.IN_FORCE, () -> ips.set(smod, true, "10.1.1.1", 1, "")));
        ips.set(admin, false, "10.2.2.2", 3000, "");
        refused(Accounts.Refusal.IN_FORCE, () -> ips.set(smod, false, "10.2.2.2", 1440, ""));
        ips.set(admin, false, "10.2.2.2", 600, "");
        assertEquals(NOW + 60 * 60_000L, ips.set(smod, false, "10.2.2.2", 60, "").until(), "one they could give, shortened as ::ipban lets it");
        assertEquals(NOW + 60_000L, ips.set(admin, false, "10.2.2.2", 1, "").until());
        assertEquals(List.of("-1 -1"), query("SELECT (SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = 'ban' AND host = '10.1.1.1'),"
                + " (SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = 'mute' AND host = '10.1.1.1')"));
    }

    /**
     * The hosts held are addresses: listed to those who see addresses, and to others each with its end alone, so a host
     * found by an account's name stays hidden.
     */
    @Test
    void the_hosts_held_are_listed_to_those_who_see_addresses() throws Exception {
        StaffActor smod = staff("Kestrel", StaffRules.SUPER_MOD);
        StaffActor admin = staff("Owl", StaffRules.ADMIN);
        ips.set(smod, true, "10.1.1.1", 1, "");
        assertEquals(new IpBans.Lists(List.of(), List.of(new IpBans.Held(null, NOW + 60_000L))), ips.lists(smod));
        assertEquals(new IpBans.Lists(List.of(), List.of(new IpBans.Held("10.1.1.1", NOW + 60_000L))), ips.lists(admin));
    }

    /**
     * A host is held by its key: an IPv6 address by its /56, in whatever form it is typed, and a mute's lift lifts the
     * mutes of the accounts last logged in from any /64 of it, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
     * An address that names no host is never held; under public_clients_only nor is one not public, as on the worlds, a
     * deliberate deviation (design §2, D-related-addresses).
     */
    @Test
    void a_host_is_held_by_its_key_and_only_an_address_that_relates() throws Exception {
        StaffActor admin = staff("Owl", StaffRules.ADMIN);
        assertEquals(new IpBans.Sanctioned("2a01:4f8:1:2a00:0:0:0:0", NOW + 3_600_000L, null, true),
                ips.set(admin, false, "2a01:4f8:1:2a17::99", 60, ""));
        assertEquals(List.of("2a01:4f8:1:2a00:0:0:0:0"), query("SELECT host FROM ip_sanctions WHERE kind = 'ban'"));
        assertEquals("2a01:4f8:1:2a00:0:0:0:0", ips.set(admin, false, "2a01:04f8:0001:2a42::/64", 60, "").host(), "a /64, as the website wrote one");
        assertEquals("2a01:4f8:1:2a00:0:0:0:0", ips.set(admin, false, "2a01:4f8:1:2a00::/56", 60, "").host());
        assertEquals("2a01:4f8:1:2a00:0:0:0:0", ips.set(admin, false, "[2a01:4f8:1:2a00::1]:443", 60, "").host());
        assertEquals("An IPv6 ban holds the /56 an address is in: 2a01:4f8:1::/48 names a wider range, or no prefix.",
                refused(Accounts.Refusal.RULES, () -> ips.set(admin, false, "2a01:4f8:1::/48", 60, "")));
        assertEquals("An IPv4 ban holds one address: 10.0.0.0/24 names a range.",
                refused(Accounts.Refusal.RULES, () -> ips.set(admin, false, "10.0.0.0/24", 60, "")));
        assertEquals("2a01:zz::1 is not an IP address or a username.",
                refused(Accounts.Refusal.RULES, () -> ips.set(admin, false, "2a01:zz::1", 60, "")));
        assertEquals("0.0.0.0 is never IP banned: it names no host",
                refused(Accounts.Refusal.RULES, () -> ips.set(admin, false, "0.0.0.0", 60, "")));
        refused(Accounts.Refusal.RULES, () -> ips.set(admin, true, "::", 60, ""));

        accounts.create("Rex", "hunter22", "0.0.0.0");
        online(1, "Rex", "2a01:4f8:1:2aff:0:0:0:0");
        accounts.mute("Rex", 60, false);
        ips.set(admin, true, "2a01:4f8:1:2a00::", 0, "");
        assertEquals(List.of("0"), query("SELECT k.v FROM accounts a JOIN users u ON u.id = a.user_id, unnest(u.cache_key, u.cache_value)"
                + " k(k, v) JOIN cache_keys n ON n.id = k.k WHERE n.name = 'mute_expires' AND a.username = 'Rex'"), "another /64 of the /56");

        assertEquals("10.1.1.1", ips.set(admin, false, "10.1.1.1", 60, "").host(), "upstream's: any address but 127.0.0.1");
        accounts.publicClientsOnly();
        assertEquals("10.1.1.2 is never IP banned: not a public address",
                refused(Accounts.Refusal.RULES, () -> ips.set(admin, false, "10.1.1.2", 60, "")));
        ip("Rex", "10.7.7.7", "0.0.0.0");
        assertEquals("Rex was a webclient-only player.", refused(Accounts.Refusal.RULES, () -> ips.set(admin, false, "Rex", 60, "")),
                "an account seen at no public address");
        assertEquals("5.6.7.9", ips.set(admin, false, "5.6.7.9", 60, "").host());
    }
}

