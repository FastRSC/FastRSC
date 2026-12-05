package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Duel;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Purpose;
import org.junit.jupiter.api.Test;

/** A duel's state ({@code Duel}, Duel.java), its request line's colour and the first striker's stream. */
class DuelTest {

    private static Player player(String name, long hash) {
        return new Player(name, hash, 18, 14);
    }

    /** The two duellists past the confirm screen, as DUEL_SECOND_ACCEPTED leaves them. */
    private static Player[] confirmed() {
        Player a = player("a", 1);
        Player b = player("b", 2);
        a.duel.recipient = b;
        b.duel.recipient = a;
        for (Player p : new Player[] {a, b}) {
            p.duel.active = true;
            p.duel.accepted = true;
            p.duel.confirmAccepted = true;
        }
        return new Player[] {a, b};
    }

    @Test
    void dueling_needs_both_sides_past_the_confirm_screen() {
        Player[] ab = confirmed();
        assertTrue(ab[0].duel.dueling());
        ab[1].duel.confirmAccepted = false;
        assertFalse(ab[0].duel.dueling());
        assertTrue(ab[1].duel.active, "active alone is the screens' state");
    }

    @Test
    void a_reset_takes_the_other_side_with_it_and_closes_both_screens() {
        Player[] ab = confirmed();
        ab[0].duel.options[Duel.NO_MAGIC] = true;
        ab[0].duel.offer.add(new Item(10, 100, false, false));
        ab[0].duel.resetAll();
        for (Player p : ab) {
            assertNull(p.duel.recipient);
            assertFalse(p.duel.active);
            assertFalse(p.duel.confirmAccepted);
            assertArrayEquals(new byte[] {0, 3, (byte) 225}, p.out.take(), "225 SEND_DUEL_CLOSE, framed");
        }
        assertFalse(ab[0].duel.options[Duel.NO_MAGIC]);
        assertTrue(ab[0].duel.offer.isEmpty());
    }

    @Test
    void a_side_no_longer_pointed_back_at_is_left_alone() {
        Player[] ab = confirmed();
        Player c = player("c", 3);
        ab[1].duel.recipient = c;
        ab[0].duel.resetAll();
        assertEquals(c, ab[1].duel.recipient);
        assertTrue(ab[1].duel.active);
    }

    @Test
    void staked_stacks_count_together_noted_or_not() {
        Player a = player("a", 1);
        a.duel.offer.add(new Item(33, 20, false, false));
        a.duel.offer.add(new Item(33, 5, true, false));
        a.duel.offer.add(new Item(10, 1, false, false));
        assertEquals(25, a.duel.countOffered(33));
    }

    @Test
    void the_request_colours_the_level_difference_as_formulae_does() {
        assertEquals("@red@", Duels.lvlDiffColour(-10));
        assertEquals("@or3@", Duels.lvlDiffColour(-7));
        assertEquals("@or2@", Duels.lvlDiffColour(-4));
        assertEquals("@or1@", Duels.lvlDiffColour(-1));
        assertEquals("@whi@", Duels.lvlDiffColour(0));
        assertEquals("@gr1@", Duels.lvlDiffColour(3));
        assertEquals("@gr2@", Duels.lvlDiffColour(6));
        assertEquals("@gr3@", Duels.lvlDiffColour(9));
        assertEquals("@gre@", Duels.lvlDiffColour(10));
    }

    @Test
    void the_pair_owner_is_the_same_whoever_asks() {
        long a = 4_239_210L;
        long b = 17L;
        assertEquals(Purpose.duelPair(a, b), Purpose.duelPair(b, a));
        assertEquals(17L * 0x9e3779b97f4a7c15L + 4_239_210L, Purpose.duelPair(a, b));
    }
}
