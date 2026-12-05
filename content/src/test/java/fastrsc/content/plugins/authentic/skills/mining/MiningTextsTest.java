package fastrsc.content.plugins.authentic.skills.mining;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.content.api.constants.ItemId;
import org.junit.jupiter.api.Test;

/**
 * Mining's texts as Jagex's servers sent them, from the gem and ore items' names in {@code ItemDefs.json}.
 */
class MiningTextsTest {

    /**
     * "You just found an emerald!", 8 of 8 from ordinary rocks (R-4d686358, R-5bdd4f50, R-b8e996e0), where upstream's
     * "a" + the name sends "a emerald" (Mining.java:244), a deliberate deviation (design §2, U224).
     */
    @Test
    void aGemFoundTakesItsArticle() {
        assertEquals("You just found an emerald!", Mining.foundGem("uncut emerald"));
        assertEquals("You just found a sapphire!", Mining.foundGem("uncut sapphire"));
        assertEquals("You just found a ruby!", Mining.foundGem("uncut ruby"));
        assertEquals("You just found a diamond!", Mining.foundGem("uncut diamond"));
    }

    /**
     * What prospecting finds, Jagex's words for each ore (R-24dbf06c, R-162e2bee, R-341296c2, R-73c712cd), where upstream
     * sends the ore item's name (Mining.java:180), a deliberate deviation (design §2, U225).
     */
    @Test
    void prospectingNamesTheOreInJagexsWords() {
        assertEquals("gold!", Mining.prospected(ItemId.GOLD.id(), "gold"));
        assertEquals("gold!", Mining.prospected(ItemId.GOLD_FAMILYCREST.id(), "gold"));
        assertEquals("mithril ore!", Mining.prospected(ItemId.MITHRIL_ORE.id(), "mithril ore"));
        assertEquals("adamantite ore!", Mining.prospected(ItemId.ADAMANTITE_ORE.id(), "adamantite ore"));
        assertEquals("runite ore!", Mining.prospected(ItemId.RUNITE_ORE.id(), "runite ore"));
        assertEquals("silver", Mining.prospected(ItemId.SILVER.id(), "Silver"));
        assertEquals("unknown ores...", Mining.prospected(ItemId.ROCKS.id(), "Rocks"));
        assertEquals("coal", Mining.prospected(ItemId.COAL.id(), "coal"));
        assertEquals("copper ore", Mining.prospected(ItemId.COPPER_ORE.id(), "copper ore"));
        assertEquals("tin ore", Mining.prospected(ItemId.TIN_ORE.id(), "tin ore"));
        assertEquals("iron ore", Mining.prospected(ItemId.IRON_ORE.id(), "iron ore"));
        assertEquals("clay", Mining.prospected(ItemId.CLAY.id(), "clay"));
        assertEquals("blurite ore", Mining.prospected(ItemId.BLURITE_ORE.id(), "blurite ore"));
    }
}
