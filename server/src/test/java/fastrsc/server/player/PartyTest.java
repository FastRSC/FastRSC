package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.MalformedPacket;
import fastrsc.server.protocol.Outbound;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The party options as the custom parser reads them, who a party's settings allow, and its packets' bytes. */
class PartyTest {

    private static final fastrsc.server.protocol.ParseContext CONTEXT = new fastrsc.server.protocol.ParseContext() {
        public boolean loggedIn() {
            return true;
        }

        public boolean duelDeclinable() {
            return false;
        }

        public boolean wantBankNotes() {
            return false;
        }

        public boolean wantDropX() {
            return false;
        }

        public boolean wantEquipmentTab() {
            return false;
        }

        public byte[] decryptRsa(byte[] block) {
            throw new UnsupportedOperationException();
        }
    };

    /** The interface option packet (199) through the custom parser. */
    private static Inbound.Options parse(byte[] b) {
        return (Inbound.Options) fastrsc.server.protocol.custom.Parser.parse(199, b, b.length, CONTEXT);
    }

    private static byte[] bytes(int... v) {
        byte[] out = new byte[v.length];
        for (int i = 0; i < v.length; i++) {
            out[i] = (byte) v[i];
        }
        return out;
    }

    @Test
    void an_invite_by_index_reads_a_signed_short_then_the_name_and_tag() {
        Inbound.Options o = parse(bytes(12, 2, 0xff, 0xfe, 'a', 'b', 10, 't', 10));
        assertEquals(-2, o.id());
        assertEquals("ab", o.name());
        assertEquals("t", o.tag());
    }

    @Test
    void strings_run_to_a_newline_or_the_end() {
        Inbound.Options o = parse(bytes(12, 9, 'b', 'o', 'b', 10, 'n'));
        assertEquals("bob", o.player());
        assertEquals("n", o.name());
        assertEquals("", o.tag());
    }

    @Test
    void a_setting_out_of_range_reads_no_state() {
        Inbound.Options o = parse(bytes(12, 7, 5));
        assertEquals(5, o.value2());
        assertEquals(0, o.value3());
        assertEquals(2, parse(bytes(12, 7, 1, 2)).value3());
    }

    @Test
    void an_unknown_or_short_option_is_refused() {
        assertThrows(MalformedPacket.class, () -> parse(bytes(12, 10)));
        assertThrows(MalformedPacket.class, () -> parse(bytes(12, 2, 1)));
        assertThrows(MalformedPacket.class, () -> parse(bytes(12, 6, 'x', 10)));
    }

    private static Player member(Party party, String name, int rank) {
        Player p = new Player(name, name.hashCode(), 18, 14);
        Party.Member m = new Party.Member(name);
        m.rank = rank;
        m.player = p;
        party.members.add(m);
        p.party = party;
        return p;
    }

    @Test
    void a_setting_of_1_lets_the_leader_and_2_a_general_too() {
        Party party = new Party();
        Player leader = member(party, "lead", Party.LEADER);
        Player general = member(party, "gen", Party.GENERAL);
        Player normal = member(party, "norm", Party.NORMAL);
        party.settings[0] = 0;
        party.settings[1] = 1;
        party.settings[2] = 2;
        assertTrue(party.allowed(0, normal));
        assertTrue(party.allowed(1, leader));
        assertFalse(party.allowed(1, general));
        assertTrue(party.allowed(2, general));
        assertFalse(party.allowed(2, normal));
        assertFalse(party.allowed(0, new Player("out", 1, 18, 14)), "no party, nothing allowed");
    }

    @Test
    void the_party_packet_is_the_leader_then_each_row() {
        Player p = new Player("a", 1, 18, 14);
        p.send(new Outbound.PartyInfo("a", true,
                List.of(new Outbound.PartyRow("a", 1, true, 10, 12, 3, 0, 0, 0, 1, 1, 0, 0L))));
        byte[] payload = bytes(116, 0, 'a', 10, 1, 1, 'a', 10, 1, 1, 10, 12, 3, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        byte[] want = new byte[payload.length + 2];
        want[1] = (byte) want.length;
        System.arraycopy(payload, 0, want, 2, payload.length);
        assertArrayEquals(want, p.out.take());
        p.send(new Outbound.PartySettings(1, 2, 0, true, false));
        assertArrayEquals(bytes(0, 9, 116, 3, 1, 2, 0, 1, 0), p.out.take());
    }
}
