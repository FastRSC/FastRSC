package fastrsc.content.api.model.entity.update;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.player.Player;

/**
 * Upstream's {@code HpUpdate} (model/entity/update/HpUpdate.java:5-41): a party member's health shown to the party, by
 * the server index it was made with; the hits are read as the update is written.
 */
public final class HpUpdate {

    private final Mob mob;
    private final int index;

    public HpUpdate(Player player, int damage) {
        this((Mob) player, damage);
    }

    /** HpUpdate.java:11-15. */
    public HpUpdate(Mob mob, int hpUpdate) {
        this.mob = mob;
        this.index = mob.getIndex();
    }

    Mob mob() {
        return mob;
    }

    int index() {
        return index;
    }
}
