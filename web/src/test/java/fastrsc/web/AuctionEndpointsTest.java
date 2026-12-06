package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.sql.Connection;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * A realm's auction house on the website over a real database: its listings for anyone, signed in or not, each by an
 * opaque handle with no id of the database's in the answer; none for a realm without the house; a staff member's delete
 * behind the {@code auction} capability, refused for a handle read before the listing changed and while no world of
 * the realm is live, made by the realm's world ({@link AuctionStandIn}) and audited once, asked again by its id answered
 * as before.
 */
class AuctionEndpointsTest {

    private static final int ARROWS = 11;
    private static final int COINS = 10;

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private long character(String name) throws Exception {
        StaffEndpointsTest.character(f, name);
        return Long.parseLong(f.query("SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = '"
                + name + "'").getFirst());
    }

    private void listing(int id, int item, int amount, int price, long seller, String name) throws Exception {
        try (Connection c = f.operator.deployment().db().connection()) {
            AuctionStandIn.listing(c, "radium", id, item, amount, price, seller, name);
        }
    }

    private JsonNode listings() throws Exception {
        HttpResponse<String> r = f.get("/api/auctions/radium");
        assertEquals(200, r.statusCode(), r.body());
        return WebFixture.MAPPER.readTree(r.body()).path("listings");
    }

    private String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    private HttpResponse<String> delete(String as, String id, String handle) throws Exception {
        return f.send("POST", "/api/staff/auctions/radium/deletes", "{\"id\":\"" + id + "\",\"listing\":\"" + handle + "\"}",
                "Cookie", cookie(as));
    }

    private static List<String> fields(JsonNode n) {
        List<String> out = new ArrayList<>();
        n.propertyNames().forEach(out::add);
        return out;
    }

    @Test
    void anyoneReadsTheListingsAndNoIdOfTheDatabasesIsInThem() throws Exception {
        f = WebFixture.auctions(dir);
        long wren = character("Wren");
        listing(7_301, ARROWS, 30, 300, wren, "Wren");
        listing(7_302, COINS, 1, 5, wren, "Wren");
        f.start();
        HttpResponse<String> r = f.get("/api/auctions/radium");
        assertEquals(200, r.statusCode(), r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
        JsonNode ls = WebFixture.MAPPER.readTree(r.body()).path("listings");
        assertEquals(2, ls.size(), r.body());
        for (JsonNode l : ls) {
            assertEquals(java.util.Set.of("handle", "item", "amount", "price", "seller"), java.util.Set.copyOf(fields(l)),
                    "the listing's fields alone");
        }
        assertEquals(ARROWS, ls.get(0).path("item").asInt());
        assertEquals(30, ls.get(0).path("amount").asInt());
        assertEquals(300, ls.get(0).path("price").asInt());
        assertEquals("Wren", ls.get(0).path("seller").asString());
        assertFalse(r.body().contains("7301") || r.body().contains("7302"), "no listing's id: " + r.body());
        assertTrue(ls.get(0).path("handle").asString().matches("[A-Za-z0-9_-]{22}"), ls.get(0).path("handle").asString());
        JsonNode realm = WebFixture.MAPPER.readTree(f.get("/api/site").body()).path("realms").get(0);
        assertTrue(realm.path("auctionHouse").asBoolean(), realm.toString());
        assertEquals(404, f.get("/api/auctions/nowhere").statusCode());
    }

    @Test
    void aRealmWithoutTheAuctionHouseListsNone() throws Exception {
        f = new WebFixture(dir);
        long wren = character("Wren");
        listing(1, ARROWS, 30, 300, wren, "Wren");
        f.start();
        assertEquals(0, listings().size());
        JsonNode realm = WebFixture.MAPPER.readTree(f.get("/api/site").body()).path("realms").get(0);
        assertFalse(realm.path("auctionHouse").asBoolean(), realm.toString());
    }

    @Test
    void aStaffDeleteIsMadeByTheRealmsWorldOnceAndAudited() throws Exception {
        f = WebFixture.auctions(dir);
        long wren = character("Wren");
        listing(1, ARROWS, 30, 300, wren, "Wren");
        listing(2, ARROWS, 10, 100, wren, "Wren");
        f.start();
        JsonNode ls = listings();
        String first = ls.get(0).path("handle").asString();
        String second = ls.get(1).path("handle").asString();

        assertEquals(401, f.send("POST", "/api/staff/auctions/radium/deletes", "{\"id\":\"" + UUID.randomUUID() + "\",\"listing\":\""
                + first + "\"}").statusCode(), "signed out");
        assertEquals(403, delete("Wren", UUID.randomUUID().toString(), first).statusCode(), "a player");
        HttpResponse<String> offline = delete("Kestrel", UUID.randomUUID().toString(), first);
        assertEquals(409, offline.statusCode(), offline.body());
        assertEquals("world offline", WebFixture.MAPPER.readTree(offline.body()).path("message").asString());
        HttpResponse<String> unknown = delete("Kestrel", UUID.randomUUID().toString(), "A".repeat(22));
        assertEquals(409, unknown.statusCode(), unknown.body());
        assertEquals("the listing has changed or is gone", WebFixture.MAPPER.readTree(unknown.body()).path("message").asString());
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM staff_auction_ops"), "nothing asked of a world");

        try (AuctionStandIn _ = new AuctionStandIn(f, 1, "radium")) {
            String id = UUID.randomUUID().toString();
            HttpResponse<String> made = delete("Kestrel", id, first);
            JsonNode o = WebFixture.MAPPER.readTree(made.body());
            if (made.statusCode() == 202) {
                o = WebFixture.MAPPER.readTree(f.get("/api/staff/auctions/deletes/" + id, "Cookie", cookie("Kestrel")).body());
            }
            assertEquals("applied", o.path("status").asString(), o.toString());
            assertEquals("Item has been removed from Auctions. Returned to collections for: Wren", o.path("line").asString());
            assertEquals(1, o.path("world").asInt());
            assertFalse(o.has("auction") || o.has("listing"), o.toString());
            assertEquals(List.of("true"), f.query("SELECT sold_out FROM auctions WHERE id = 1"));
            assertEquals(List.of("30 Removed by Kestrel false"), f.query("SELECT amount, explanation, claimed FROM auction_claims"));
            assertEquals(List.of("Kestrel 30 300 Wren " + id), f.query("SELECT issuer, detail->>'amount', detail->>'price',"
                    + " detail->>'seller', detail->>'request' FROM staff_actions WHERE action = 'auction_delete'"), "audited once");
            assertEquals(1, listings().size(), "the listing off the page at once");
            assertEquals(second, listings().get(0).path("handle").asString(), "the other's handle as it was");

            // Asked again by its id: answered as before, made once.
            HttpResponse<String> again = delete("Kestrel", id, first);
            assertEquals("applied", WebFixture.MAPPER.readTree(again.body()).path("status").asString(), again.body());
            assertEquals(List.of("1"), f.query("SELECT count(*) FROM auction_claims"));
            assertEquals(List.of("1"), f.query("SELECT count(*) FROM staff_actions WHERE action = 'auction_delete'"));

            // The deleted listing's handle under a new id: gone.
            HttpResponse<String> stale = delete("Kestrel", UUID.randomUUID().toString(), first);
            assertEquals(409, stale.statusCode(), stale.body());

            // A handle read before the listing changed in the world: refused, the listing as it is.
            f.query("UPDATE auctions SET amount_left = 4, version = version + 1 WHERE id = 2 RETURNING id");
            HttpResponse<String> moved = delete("Kestrel", UUID.randomUUID().toString(), second);
            assertEquals(409, moved.statusCode(), moved.body());
            assertEquals(List.of("false"), f.query("SELECT sold_out FROM auctions WHERE id = 2"));
            assertEquals(List.of("1"), f.query("SELECT count(*) FROM auction_claims"));
        }
    }
}
