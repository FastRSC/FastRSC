package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.net.InetAddress;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import org.junit.jupiter.api.Test;

/**
 * Whose word on a connection's client is taken, and what it says: a trusted peer's headers read from the right past the
 * trusted hops, a peer not trusted its own client whatever it sends, a malformed header refused.
 * A deliberate deviation (design §2, D-trusted-proxies).
 */
class ClientAddressesTest {

    private static final InetAddress LOOPBACK = InetAddress.ofLiteral("127.0.0.1");
    private static final InetAddress STRANGER = InetAddress.ofLiteral("192.0.2.50");

    private static ClientAddresses rules(String trusted, String headers) {
        return ClientAddresses.of(trusted, headers, "off");
    }

    private static Optional<String> client(ClientAddresses r, InetAddress peer, Map<String, String> headers) {
        return r.client(peer, headers::get).map(InetAddress::getHostAddress);
    }

    @Test
    void off_by_default_every_peer_is_its_own_client() {
        ClientAddresses none = ClientAddresses.read(ConfSettings.empty());
        assertEquals(ClientAddresses.NONE, none);
        assertFalse(none.on());
        assertEquals(Optional.of("127.0.0.1"), client(none, LOOPBACK, Map.of("cf-connecting-ip", "198.51.100.7")));
    }

    @Test
    void a_peer_not_trusted_cannot_name_another_client() {
        ClientAddresses r = rules("127.0.0.1", "CF-Connecting-IP X-Forwarded-For");
        assertEquals(Optional.of("192.0.2.50"), client(r, STRANGER, Map.of("cf-connecting-ip", "198.51.100.7")));
        assertEquals(Optional.of("192.0.2.50"), client(r, STRANGER, Map.of("x-forwarded-for", "198.51.100.7")));
        // Malformed from a stranger is not refused: its headers are never read.
        assertEquals(Optional.of("192.0.2.50"), client(r, STRANGER, Map.of("cf-connecting-ip", "garbage")));
    }

    @Test
    void a_trusted_peer_names_its_client_the_first_header_present_winning() {
        ClientAddresses r = rules("127.0.0.1", "CF-Connecting-IP, X-Forwarded-For");
        assertEquals(Optional.of("198.51.100.7"), client(r, LOOPBACK, Map.of("cf-connecting-ip", "198.51.100.7",
                "x-forwarded-for", "203.0.113.1")));
        assertEquals(Optional.of("203.0.113.1"), client(r, LOOPBACK, Map.of("x-forwarded-for", "203.0.113.1")));
        assertEquals(Optional.of("127.0.0.1"), client(r, LOOPBACK, Map.of()), "a trusted peer that names no one is the client");
        assertEquals(Optional.of("127.0.0.1"), client(r, LOOPBACK, Map.of("cf-connecting-ip", "  ")));
    }

    @Test
    void forwarded_for_is_read_from_the_right_past_the_trusted_hops() {
        ClientAddresses r = rules("127.0.0.1 10.0.0.0/8", "X-Forwarded-For");
        // The client's own claim, 1.1.1.1, is left of the hop the first proxy appended.
        assertEquals(Optional.of("198.51.100.7"), client(r, LOOPBACK, Map.of("x-forwarded-for", "1.1.1.1, 198.51.100.7, 10.1.2.3")));
        assertEquals(Optional.of("198.51.100.7"), client(r, LOOPBACK, Map.of("x-forwarded-for", "198.51.100.7,10.1.2.3,10.9.9.9")));
        assertEquals(Optional.empty(), client(r, LOOPBACK, Map.of("x-forwarded-for", "10.1.2.3, 10.9.9.9")),
                "every hop trusted: refused, as no proxy names itself the client");
        assertEquals(Optional.empty(), client(r, LOOPBACK, Map.of("x-forwarded-for", "127.0.0.1")),
                "nor may a client name the loopback address, exempt from the per-IP limits");
        assertEquals(Optional.of("198.51.100.7"), client(r, LOOPBACK, Map.of("x-forwarded-for", "198.51.100.7:5123, 10.1.2.3")),
                "a hop with a port");
    }

    @Test
    void ipv6_peers_blocks_and_clients() {
        ClientAddresses r = ClientAddresses.of("::1 fd00::/8 127.0.0.1", "X-Forwarded-For", "off");
        InetAddress v6Loopback = InetAddress.ofLiteral("::1");
        assertTrue(r.trusts(v6Loopback));
        assertTrue(r.trusts(InetAddress.ofLiteral("fd12:3456::1")));
        assertFalse(r.trusts(InetAddress.ofLiteral("fe80::1")));
        assertFalse(r.trusts(InetAddress.ofLiteral("2001:db8::1")));
        assertEquals(Optional.of("2001:db8:0:0:0:0:0:0"), client(r, v6Loopback, Map.of("x-forwarded-for", "2001:db8::7, fd00::2")),
                "an IPv6 client by its /64");
        assertEquals(Optional.of("2001:db8:1:2:0:0:0:0"), client(r, LOOPBACK, Map.of("x-forwarded-for", "[2001:db8:1:2:3:4:5:6]:443")));
        assertEquals(Optional.of("198.51.100.7"), client(r, v6Loopback, Map.of("x-forwarded-for", "::ffff:198.51.100.7")),
                "an IPv4-mapped address is its IPv4 one");
        assertEquals(Optional.of("2001:db8:0:0:0:0:0:9"), client(r, InetAddress.ofLiteral("2001:db8::9"),
                Map.of("x-forwarded-for", "198.51.100.7")), "an IPv6 stranger is its own client");
    }

    @Test
    void a_trusted_peers_malformed_header_refuses_the_connection() {
        ClientAddresses r = rules("127.0.0.1", "CF-Connecting-IP X-Forwarded-For");
        for (String bad : new String[] {"garbage", "example.com", "198.51.100.7, ", "198.51.100.7,,", "198.51.100.300", "1.2.3.4:99999",
                "[2001:db8::1", "2001:db8::1:80:x", "unknown", "198.51.100.7 203.0.113.1", "127.1", "2130706433", "0x7f.0.0.1",
                "fe80::1%1", "fe80::1%eth0", "010.1.2.3", "a".repeat(5000)}) {
            assertEquals(Optional.empty(), client(r, LOOPBACK, Map.of("cf-connecting-ip", bad)), bad);
        }
        // A malformed hop left of the client is never read.
        assertEquals(Optional.of("198.51.100.7"), client(r, LOOPBACK, Map.of("x-forwarded-for", "garbage, 198.51.100.7")));
    }

    @Test
    void the_keys_are_read_and_checked() {
        ClientAddresses r = ClientAddresses.read(ConfSettings.empty().override(Map.of("trusted_proxies", "127.0.0.1/32 ::1",
                "client_address_headers", "CF-Connecting-IP", "proxy_protocol", "required")));
        assertEquals(2, r.trusted().size());
        assertEquals(java.util.List.of("cf-connecting-ip"), r.headers());
        assertEquals(ClientAddresses.ProxyProtocol.REQUIRED, r.proxyProtocol());
        assertEquals(ClientAddresses.ProxyProtocol.OPTIONAL, ClientAddresses.of("10.0.0.0/8", "", "Optional").proxyProtocol());
        assertThrows(ConfigException.class, () -> ClientAddresses.of("", "X-Forwarded-For", "off"), "headers need trusted proxies");
        assertThrows(ConfigException.class, () -> ClientAddresses.of("", "", "required"), "PROXY needs trusted proxies");
        assertThrows(ConfigException.class, () -> ClientAddresses.of("localhost", "", "off"), "no names looked up");
        assertThrows(ConfigException.class, () -> ClientAddresses.of("10.0.0.0/33", "", "off"));
        assertThrows(ConfigException.class, () -> ClientAddresses.of("10.0.0.0/x", "", "off"));
        assertThrows(ConfigException.class, () -> ClientAddresses.of("127.0.0.1", "X-Forwarded:For", "off"));
        assertThrows(ConfigException.class, () -> ClientAddresses.of("127.0.0.1", "", "sometimes"));
    }

    @Test
    void a_block_holds_its_leading_bits_alone() {
        ClientAddresses r = rules("192.168.4.0/22", "");
        assertTrue(r.trusts(InetAddress.ofLiteral("192.168.4.1")));
        assertTrue(r.trusts(InetAddress.ofLiteral("192.168.7.255")));
        assertFalse(r.trusts(InetAddress.ofLiteral("192.168.8.0")));
        assertFalse(r.trusts(InetAddress.ofLiteral("192.168.3.255")));
        assertTrue(rules("0.0.0.0/0", "").trusts(STRANGER));
        assertFalse(rules("0.0.0.0/0", "").trusts(InetAddress.ofLiteral("::1")), "a block holds its own family alone");
    }

    private static ClientAddresses publicOnly(String trusted, String headers, String accounts) {
        return ClientAddresses.of(trusted, headers, trusted.isEmpty() ? "off" : "required", true, accounts);
    }

    /**
     * Under public_clients_only a trusted peer names a public client or is refused: one sending no header, a header naming
     * an address not public, as a malformed one is; a peer not trusted is still its own client, its login the gate.
     * A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void public_clients_only_refuses_a_trusted_peer_that_names_no_public_client() {
        ClientAddresses r = publicOnly("127.0.0.1 ::1", "CF-Connecting-IP", "");
        assertEquals(Optional.of("5.6.7.8"), client(r, LOOPBACK, Map.of("cf-connecting-ip", "5.6.7.8")));
        assertEquals(Optional.of("2a01:4f8:1:2:0:0:0:0"), client(r, InetAddress.ofLiteral("::1"),
                Map.of("cf-connecting-ip", "2a01:4f8:1:2:3:4:5:6")), "an IPv6 client, by its /64");
        assertEquals(Optional.of("5.6.7.8"), client(r, LOOPBACK, Map.of("cf-connecting-ip", "::ffff:5.6.7.8")),
                "an IPv4-mapped one is its IPv4 address");
        assertEquals(new ClientAddresses.Resolved.Refused("it names no client by cf-connecting-ip (public_clients_only)"),
                r.resolve(LOOPBACK, Map.<String, String>of()::get), "no header: refused, where upstream's rules take the peer");
        assertEquals(Optional.empty(), client(r, LOOPBACK, Map.of("cf-connecting-ip", " ")), "a blank one is none");
        for (String inside : new String[] {"10.1.2.3", "172.16.0.1", "192.168.1.5", "100.64.0.1", "169.254.1.1", "127.0.0.2", "0.0.0.0",
                "255.255.255.255", "240.1.2.3", "224.0.0.1", "192.0.2.1", "198.51.100.7", "203.0.113.1", "fd00::1", "fe80::1", "::",
                "2001:db8::1", "ff02::1", "::ffff:10.1.2.3"}) {
            ClientAddresses.Resolved got = r.resolve(LOOPBACK, Map.of("cf-connecting-ip", inside)::get);
            assertTrue(got instanceof ClientAddresses.Resolved.Refused f && f.why().contains("not a public address"),
                    inside + ": " + got);
        }
        assertEquals(new ClientAddresses.Resolved.Refused("its cf-connecting-ip header is malformed"),
                r.resolve(LOOPBACK, Map.of("cf-connecting-ip", "garbage")::get));
        assertEquals(new ClientAddresses.Resolved.Refused("a trusted proxy's WebSocket names no client: client_address_headers is"
                + " unset (public_clients_only)"), publicOnly("127.0.0.1", "", "").resolve(LOOPBACK, n -> null));
        // A peer not trusted is its own client, a private one too: its login is refused, not its connection.
        assertEquals(Optional.of("192.168.1.5"), client(r, InetAddress.ofLiteral("192.168.1.5"), Map.of("cf-connecting-ip", "5.6.7.8")));
    }

    /** What a public address is. A deliberate deviation (design §2, D-public-clients). */
    @Test
    void a_public_address_is_one_a_client_on_the_internet_has() {
        for (String yes : new String[] {"5.6.7.8", "1.1.1.1", "8.8.8.8", "100.63.255.255", "100.128.0.0", "172.15.255.255", "172.32.0.0",
                "192.167.255.255", "192.169.0.0", "223.255.255.255", "2a01:4f8::1", "2606:4700::6810:84e5", "2001:0:53aa:64c::1",
                "2002:c000:204::1", "2001:4860:4860:0:0:0:0:0"}) {
            assertTrue(ClientAddresses.isPublic(yes), yes);
        }
        for (String no : new String[] {"127.0.0.1", "0:0:0:0:0:0:0:1", "::1", "0.0.0.0", "::", "10.0.0.1", "172.31.255.255", "192.168.0.1",
                "100.64.0.0", "100.127.255.255", "169.254.169.254", "192.0.0.8", "198.18.0.1", "224.1.1.1", "240.0.0.1",
                "255.255.255.255", "fc00::1", "fdff::1", "fe80::1", "fe80:0:0:0:0:0:0:1%2", "ff00::1", "2001:db8:1::1", "3fff::1",
                "2001:2::1", "64:ff9b::1.2.3.4", "::1.2.3.4", "garbage", "", "localhost"}) {
            assertFalse(ClientAddresses.isPublic(no), no);
        }
    }

    /**
     * Who may play from an address not public under public_clients_only: the accounts of operator_local_accounts, by name
     * or prefix, any case, {@code _} a space; any session under upstream's rules.
     * A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void operator_local_accounts_alone_play_from_an_address_not_public() {
        ClientAddresses r = ClientAddresses.read(ConfSettings.empty().override(Map.of("public_clients_only", "true",
                "operator_local_accounts", "Bot* Probe*, Ops_Bot")));
        assertTrue(r.publicOnly());
        assertEquals(java.util.List.of("bot*", "probe*", "ops bot"), r.operatorLocal());
        assertEquals(ClientAddresses.Standing.OPERATOR_LOCAL, r.standing("127.0.0.1", "Bot0001"));
        assertEquals(ClientAddresses.Standing.OPERATOR_LOCAL, r.standing("0:0:0:0:0:0:0:1", "bot1500"));
        assertEquals(ClientAddresses.Standing.OPERATOR_LOCAL, r.standing("192.168.1.5", "PROBE042"));
        assertEquals(ClientAddresses.Standing.OPERATOR_LOCAL, r.standing("10.0.0.9", "ops bot"));
        assertEquals(ClientAddresses.Standing.OPERATOR_LOCAL, r.standing("10.0.0.9", "Ops_Bot"));
        assertEquals(ClientAddresses.Standing.REFUSED, r.standing("127.0.0.1", "Bob"));
        assertEquals(ClientAddresses.Standing.REFUSED, r.standing("127.0.0.1", "Ops Bot2"), "a name is the whole name");
        assertEquals(ClientAddresses.Standing.REFUSED, r.standing("127.0.0.1", "NotBot1"), "a prefix starts the name");
        assertEquals(ClientAddresses.Standing.REFUSED, r.standing("fe80:0:0:0:0:0:0:1%eth0", "Bob"));
        assertEquals(ClientAddresses.Standing.RECORDED, r.standing("5.6.7.8", "Bob"));
        assertEquals(ClientAddresses.Standing.RECORDED, r.standing("5.6.7.8", "Bot0001"), "a public address is recorded, the"
                + " operator's account's too");
        assertEquals(ClientAddresses.Standing.RECORDED, ClientAddresses.NONE.standing("127.0.0.1", "Bob"), "upstream's: any");
        assertEquals(ClientAddresses.Standing.REFUSED, ClientAddresses.read(ConfSettings.empty().override(Map.of(
                "public_clients_only", "true"))).standing("127.0.0.1", "Bot0001"), "none listed: none local");
        assertThrows(ConfigException.class, () -> ClientAddresses.read(ConfSettings.empty().override(Map.of(
                "operator_local_accounts", "Bot*"))), "the list needs public_clients_only");
        assertThrows(ConfigException.class, () -> ClientAddresses.read(ConfSettings.empty().override(Map.of(
                "public_clients_only", "yes"))));
        for (String bad : new String[] {"*", "St*ress", "**", "thirteenchars", "thirteenchar**"}) {
            assertThrows(ConfigException.class, () -> ClientAddresses.of("", "", "off", true, bad), bad);
        }
    }

    /**
     * Under public_clients_only a bot link from an address not public takes up no held channel whose login's address was
     * public; its open is refused. A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void a_bot_link_takes_up_only_a_channel_of_its_own_standing() {
        assertFalse(BotTransport.mayTakeUp(true, "127.0.0.1", "5.6.7.8"));
        assertFalse(BotTransport.mayTakeUp(true, "192.168.1.5", "2a01:4f8:1:2:0:0:0:0"));
        assertFalse(BotTransport.mayTakeUp(true, "5.6.7.8", "127.0.0.1"), "a public link takes up no operator-local channel");
        assertTrue(BotTransport.mayTakeUp(true, "5.6.7.9", "5.6.7.8"), "a public link: the token decides, as upstream's rules");
        assertTrue(BotTransport.mayTakeUp(true, "127.0.0.1", "127.0.0.1"), "the operator's own channel, from its own box");
        assertTrue(BotTransport.mayTakeUp(false, "127.0.0.1", "5.6.7.8"), "off: any");
    }

    /** One text per address, the worlds' and the website's: IPv4 dotted, IPv6 by its /64 as getHostAddress writes it. */
    @Test
    void every_form_of_an_address_reads_as_one_text() {
        assertEquals("2a01:4f8:1:2:0:0:0:0", ClientAddresses.canonical("2a01:04f8:0001:0002::/64"), "the website's old form");
        assertEquals("2a01:4f8:1:2:0:0:0:0", ClientAddresses.canonical("[2A01:4F8:1:2::99]:443"));
        assertEquals("2a01:4f8:1:2:0:0:0:0", ClientAddresses.canonical("/2a01:4f8:1:2:aa:bb:cc:dd"));
        assertEquals("5.6.7.8", ClientAddresses.canonical(" /5.6.7.8:43594 "));
        assertEquals("0:0:0:0:0:0:0:1", ClientAddresses.canonical("::1"), "loopback stays whole");
        assertEquals("5.6.7.8", ClientAddresses.canonical("::ffff:5.6.7.8"));
        for (String bad : new String[] {null, "", "localhost", "5.6.7", "5.6.7.8/24", "fe80::1%eth0", "2a01::/x"}) {
            assertEquals(null, ClientAddresses.canonical(bad), String.valueOf(bad));
        }
    }

    /**
     * An address relates characters and takes IP holds unless it names no host, does not read, or is 127.0.0.1; under
     * public_clients_only, unless it is public too. A deliberate deviation (design §2, D-related-addresses).
     */
    @Test
    void an_address_relates_when_it_names_a_host() {
        for (String no : new String[] {null, "", "0.0.0.0", "::", "0:0:0:0:0:0:0:0", "127.0.0.1", "/127.0.0.1:5", "junk"}) {
            assertFalse(ClientAddresses.relatable(no, false), String.valueOf(no));
            assertFalse(ClientAddresses.relatable(no, true), String.valueOf(no));
        }
        for (String lan : new String[] {"10.1.2.3", "192.168.1.5", "127.0.0.2", "::1", "fd00::1"}) {
            assertTrue(ClientAddresses.relatable(lan, false), lan + ": upstream's");
            assertFalse(ClientAddresses.relatable(lan, true), lan + ": not public");
        }
        assertTrue(ClientAddresses.relatable("5.6.7.8", true));
        assertTrue(ClientAddresses.relatable("2a01:04f8:0001:0002::/64", true));
    }

    /** An IPv6 hold's key is its /56, every /64 of which it holds. A deliberate deviation (design §2, D-ipv6-sanction-prefix). */
    @Test
    void an_ipv6_hold_is_keyed_by_its_56() {
        assertEquals("5.6.7.8", ClientAddresses.sanctionKey("5.6.7.8:1"));
        assertEquals("2a01:4f8:1:200:0:0:0:0", ClientAddresses.sanctionKey("2a01:4f8:1:2ff:1:2:3:4"));
        assertEquals(null, ClientAddresses.sanctionKey("junk"));
        List<String> held = ClientAddresses.held("2a01:4f8:1:2a17::");
        assertEquals(256, held.size());
        assertEquals("2a01:4f8:1:2a00:0:0:0:0", held.getFirst());
        assertEquals("2a01:4f8:1:2aff:0:0:0:0", held.getLast());
        assertEquals(List.of("5.6.7.8"), ClientAddresses.held("5.6.7.8"));
        assertTrue(ClientAddresses.sameHold("2a01:4f8:1:2a17::", "2a01:4f8:1:2a00:0:0:0:0"));
        assertFalse(ClientAddresses.sameHold("2a01:4f8:1:2a17::", "2a01:4f8:1:2b00:0:0:0:0"));
        assertFalse(ClientAddresses.sameHold("5.6.7.8", "5.6.7.9"));
    }
}

