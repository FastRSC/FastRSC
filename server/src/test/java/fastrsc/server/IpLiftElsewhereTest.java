package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.player.Player;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * An IP mute lifted on another world or the website reaches this world as its key; the players online it lifts are every
 * one the hold held, an IPv6 one's whole /56, each player counted by its /64, so none of them keeps the mute and writes it
 * back at its next save. A deliberate deviation (design §2, D-ipv6-sanction-prefix).
 */
class IpLiftElsewhereTest {

    private static Player at(String name, String ip) {
        Player p = new Player(name, 1, 18, 14);
        p.loginIp = ip;
        return p;
    }

    @Test
    void a_lift_from_elsewhere_reaches_every_player_its_hold_held() {
        Player first = at("First", "2a01:4f8:1:2a00:0:0:0:0");
        Player other = at("Other", "2a01:4f8:1:2aff:0:0:0:0");
        Player next = at("Next", "2a01:4f8:1:2b00:0:0:0:0");
        Player v4 = at("Four", "5.6.7.8");
        Player v4b = at("Fourb", "5.6.7.9");
        List<Player> online = List.of(first, other, next, v4, v4b);
        assertEquals(List.of(first, other), GameServer.heldOnline("2a01:4f8:1:2a00:0:0:0:0", online), "the /56's every /64");
        assertEquals(List.of(v4), GameServer.heldOnline("5.6.7.8", online), "an IPv4 address alone");
    }
}
