package fastrsc.content.api.plugins.triggers;

import fastrsc.content.api.external.SpellDef;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;

public interface SpellLocTrigger {
	void onSpellLoc(Script script, Player player, GameObject gameObject, SpellDef spell);
	boolean blockSpellLoc(Player player, GameObject gameObject, SpellDef spell);
}
