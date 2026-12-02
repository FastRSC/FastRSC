package fastrsc.content.api.net.rsc.handlers;

import fastrsc.content.api.external.SpellDef;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.PayloadProcessor;
import fastrsc.content.api.net.rsc.enums.OpcodeIn;
import fastrsc.content.api.net.rsc.struct.incoming.SpellStruct;

/** Upstream's {@code SpellHandler} (com/openrsc/server/net/rsc/handlers/SpellHandler.java): the spell helpers content calls, the engine's. */
public class SpellHandler implements PayloadProcessor<SpellStruct, OpcodeIn> {

    /** SpellHandler.java:153-156: the runes checked and taken, the magic cape's roll included; the engine's. */
    public static boolean checkAndRemoveRunes(Player player, SpellDef spell) {
        return player.getWorld().handlers().spells().checkAndRemoveRunes(player.engine(), spell.engine(), null);
    }

    /** SpellHandler.java:628-630: with the experience; the engine's. */
    public static void finalizeSpell(Player player, SpellDef spell, String message) {
        player.getWorld().handlers().spells().finalizeSpell(player.engine(), spell.engine(), message, true);
    }
}
