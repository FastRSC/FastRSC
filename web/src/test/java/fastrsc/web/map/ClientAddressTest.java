package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Map;
import org.junit.jupiter.api.Test;

class ClientAddressTest {

    @Test
    void theHeaderIsBelievedOnlyFromATrustedProxy() {
        ClientAddress a = ClientAddress.parse("X-Forwarded-For", "127.0.0.1, ::1");
        assertEquals("203.0.113.9", a.of("127.0.0.1", Map.of("x-forwarded-for", "203.0.113.9")::get));
        assertEquals("203.0.113.9", a.of("127.0.0.1", Map.of("x-forwarded-for", "10.9.9.9, 203.0.113.9")::get),
                "the address the proxy saw, last");
        assertEquals("203.0.113.9", a.of("127.0.0.1", Map.of("x-forwarded-for", "10.9.9.9, 203.0.113.9, 127.0.0.1")::get),
                "past the trusted hops");
        assertEquals("198.51.100.4", a.of("198.51.100.4", Map.of("x-forwarded-for", "203.0.113.9")::get),
                "a header from anyone else is ignored");
        assertEquals("127.0.0.1", a.of("127.0.0.1", Map.<String, String>of()::get));
        assertEquals("?", a.of("127.0.0.1", Map.of("x-forwarded-for", "not an address")::get));
        assertEquals("2001:db8:1:2:0:0:0:0", a.of("::1", Map.of("x-forwarded-for", "2001:db8:1:2:3:4:5:6")::get),
                "IPv6 counts by its /64");
        assertEquals("?", a.of("127.0.0.1", Map.of("x-forwarded-for", "127.0.0.1")::get), "a header naming a proxy alone");
    }

    @Test
    void theHeadersAreTriedInOrder() {
        ClientAddress a = ClientAddress.parse("CF-Connecting-IP X-Forwarded-For", "127.0.0.0/8");
        assertEquals("198.51.100.7", a.of("127.0.0.1", Map.of("cf-connecting-ip", "198.51.100.7",
                "x-forwarded-for", "203.0.113.9")::get));
        assertEquals("203.0.113.9", a.of("127.0.0.2", Map.of("x-forwarded-for", "203.0.113.9")::get), "a block trusted");
    }

    @Test
    void withoutAHeaderEveryAddressIsTheConnections() {
        ClientAddress a = ClientAddress.parse("", "127.0.0.1");
        assertEquals("127.0.0.1", a.of("127.0.0.1", Map.of("x-forwarded-for", "203.0.113.9")::get));
        assertEquals("?", a.of(null, Map.<String, String>of()::get));
        assertThrows(IllegalArgumentException.class, () -> ClientAddress.parse("X-Forwarded-For", "proxy.example"));
    }

    @Test
    void httpsIsBelievedOnlyFromATrustedProxy() {
        ClientAddress a = ClientAddress.parse("CF-Connecting-IP", "127.0.0.1, ::1");
        assertTrue(a.forwardedHttps("127.0.0.1", "https"));
        assertTrue(a.forwardedHttps("::1", "http, https"), "the protocol the proxy saw, last");
        assertFalse(a.forwardedHttps("127.0.0.1", "http"));
        assertFalse(a.forwardedHttps("127.0.0.1", null));
        assertFalse(a.forwardedHttps("192.168.1.20", "https"), "a header from anyone else is ignored");
    }

    /**
     * Under public_clients_only a request naming no public client is refused a user and a character, with its reason, and
     * recorded as 0.0.0.0, a deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void underPublicClientsOnlyNoClientButAPublicOneIsRecorded() {
        ClientAddress a = ClientAddress.parse("CF-Connecting-IP", "127.0.0.1, ::1", true);
        assertTrue(a.publicOnly());
        Map<String, String> pub = Map.of("cf-connecting-ip", "5.6.7.8");
        assertNull(a.refusal("127.0.0.1", pub::get));
        assertEquals("5.6.7.8", a.recorded("127.0.0.1", pub::get));
        assertEquals("2a01:4f8:1:2:0:0:0:0", a.recorded("::1", Map.of("cf-connecting-ip", "2a01:4f8:1:2:3:4:5:6")::get),
                "a public IPv6 client by its /64");
        assertNull(a.refusal("5.6.7.9", Map.<String, String>of()::get), "an untrusted public peer is its own client");
        assertEquals("5.6.7.9", a.recorded("5.6.7.9", Map.<String, String>of()::get));

        Map<String, String> lan = Map.of("cf-connecting-ip", "10.0.0.5");
        assertEquals("its cf-connecting-ip header names 10.0.0.5, not a public address (public_clients_only)",
                a.refusal("127.0.0.1", lan::get));
        assertEquals("0.0.0.0", a.recorded("127.0.0.1", lan::get));
        assertEquals("10.0.0.5", a.of("127.0.0.1", lan::get), "the log's and the rate limit's address is still the client's");
        assertEquals("it names no client by cf-connecting-ip (public_clients_only)", a.refusal("127.0.0.1", Map.<String, String>of()::get));
        assertEquals("0.0.0.0", a.recorded("127.0.0.1", Map.<String, String>of()::get));
        assertEquals("127.0.0.1", a.of("127.0.0.1", Map.<String, String>of()::get));
        assertEquals("192.168.1.20 is not a public address (public_clients_only)", a.refusal("192.168.1.20", pub::get),
                "an untrusted private peer's header is ignored and it is its own client");
        assertEquals("0.0.0.0", a.recorded("192.168.1.20", pub::get));
        assertEquals("its connection's address does not read (public_clients_only)", a.refusal(null, pub::get));
        assertEquals("0.0.0.0", a.recorded(null, pub::get));
        assertEquals("0.0.0.0", a.recorded("127.0.0.1", Map.of("cf-connecting-ip", "garbage")::get));

        ClientAddress bare = ClientAddress.parse("", "127.0.0.1", true);
        assertEquals("a trusted proxy names no client: client_address_header is unset (public_clients_only)",
                bare.refusal("127.0.0.1", Map.<String, String>of()::get));
    }

    @Test
    void withoutPublicClientsOnlyEveryRequestIsRecordedWithItsAddress() {
        ClientAddress a = ClientAddress.parse("CF-Connecting-IP", "127.0.0.1, ::1");
        assertFalse(a.publicOnly());
        assertNull(a.refusal("127.0.0.1", Map.<String, String>of()::get));
        assertEquals("127.0.0.1", a.recorded("127.0.0.1", Map.<String, String>of()::get));
        assertEquals("10.0.0.5", a.recorded("127.0.0.1", Map.of("cf-connecting-ip", "10.0.0.5")::get));
        assertEquals("?", a.recorded("127.0.0.1", Map.of("cf-connecting-ip", "garbage")::get));
    }
}
