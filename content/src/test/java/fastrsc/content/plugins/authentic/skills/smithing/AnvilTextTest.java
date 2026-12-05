package fastrsc.content.plugins.authentic.skills.smithing;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/**
 * The anvil's "You hammer the metal and make ..." names what was made as Jagex's did, never its metal: 1,142 lines in
 * 28 recordings, bronze to runite (R-175a3b2c, R-6b682257, R-136ad9c4, R-ab1cc575), where upstream's is "a " or the
 * amount, then the item's whole name lowercased (Smithing.java:325-331), a deliberate deviation (design §2, U226).
 * The names are {@code ItemDefs.json}'s.
 */
class AnvilTextTest {

    @Test
    void oneItemIsNamedWithoutItsMetal() {
        assertEquals("a kite shield", Smithing.hammered("Bronze Kite Shield", false, 1));
        assertEquals("a chain mail body", Smithing.hammered("Steel Chain Mail Body", false, 1));
        assertEquals("a plate mail legs", Smithing.hammered("Iron Plate Mail Legs", false, 1));
        assertEquals("a medium helmet", Smithing.hammered("Medium Rune Helmet", false, 1));
        assertEquals("a battle axe", Smithing.hammered("Steel battle Axe", false, 1));
        assertEquals("a 2-handed sword", Smithing.hammered("Iron 2-handed Sword", false, 1));
        assertEquals("a dagger", Smithing.hammered("rune dagger", false, 1));
        assertEquals("an axe", Smithing.hammered("Steel Axe", false, 1));
    }

    @Test
    void aBatchIsCountedWithoutItsMetal() {
        assertEquals("10 arrow heads", Smithing.hammered("mithril arrow heads", true, 10));
        assertEquals("7 dart tips.", Smithing.hammered("Mithril dart tips", true, 7));
        assertEquals("some throwing knives.", Smithing.hammered("Steel throwing knife", false, 2));
    }
}
