package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import fastrsc.world.defs.SpellDef;

/** What content's spell plugins reach of upstream's {@code SpellHandler} and {@code EntityHandler.getSpellDef}. */
public final class Spells {

    private final Magic magic;

    Spells(Magic magic) {
        this.magic = magic;
    }

    /**
     * {@code EntityHandler.getSpellDef(Spells)} (EntityHandler.java:1039-1050): the first definition whose name,
     * without dashes and brackets and with spaces as underscores, is the {@code Spells} constant's; null for none.
     */
    public SpellDef spellDef(String spellsName) {
        return magic.spellDefNamed(spellsName);
    }

    /**
     * {@code SpellHandler.checkAndRemoveRunes(player, spell, magicCapeActivated)} (SpellHandler.java:153-177):
     * a null {@code capeActivated}, as the two-argument form passes, may roll the magic cape; false checks the
     * runes without it; true takes nothing. False when the runes are short, its message sent.
     */
    public boolean checkAndRemoveRunes(Player p, SpellDef spell, Boolean capeActivated) {
        return magic.checkAndRemoveRunes(p, spell, capeActivated);
    }

    /**
     * {@code SpellHandler.finalizeSpell(player, spell, message, giveExp)} (SpellHandler.java:628-641); the
     * three-argument form gives the experience.
     */
    public void finalizeSpell(Player p, SpellDef spell, String message, boolean giveExp) {
        magic.finalizeSpell(p, spell, message, giveExp);
    }
}
