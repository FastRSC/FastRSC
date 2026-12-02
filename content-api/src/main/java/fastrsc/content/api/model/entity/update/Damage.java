package fastrsc.content.api.model.entity.update;

import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.entity.Mob;

/**
 * Upstream's {@code Damage} (com/openrsc/server/model/entity/update/Damage.java): a hit splat. Its hits are read when
 * the update is written, as upstream's {@code getCurHits} and {@code getMaxHits} are (GameStateUpdater.java:525-531,
 * :804-811).
 */
public class Damage {

    private final Mob mob;
    private int damage;
    private int index;

    /** Damage.java:12-16. */
    public Damage(Mob mob, int damage) {
        this.mob = mob;
        this.setDamage(damage);
        this.setIndex(mob.getIndex());
    }

    /** Damage.java:18-20. */
    public int getCurHits() {
        return mob.getSkills().getLevel(Skill.HITS.id());
    }

    public int getDamage() {
        return damage;
    }

    public void setDamage(int damage) {
        this.damage = damage;
    }

    /** Damage.java:30-32. */
    public int getMaxHits() {
        return mob.getSkills().getMaxStat(Skill.HITS.id());
    }

    public int getIndex() {
        return index;
    }

    public void setIndex(int index) {
        this.index = index;
    }

    Mob mob() {
        return mob;
    }
}
