package fastrsc.content.api.model.entity.update;

import fastrsc.content.api.model.entity.Mob;

/**
 * Upstream's {@code UpdateFlags} (model/entity/update/UpdateFlags.java): what the next update packets
 * carry, a view over the engine mob's flags, which the engine resets at cleanup.
 */
public final class UpdateFlags {

    private final fastrsc.server.model.Mob mob;

    public UpdateFlags(fastrsc.server.model.Mob mob) {
        this.mob = mob;
    }

    /** UpdateFlags.java:71-73, 130-132: a player's, the only kind content changes the appearance of. */
    public void setAppearanceChanged(boolean b) {
        if (!(mob instanceof fastrsc.server.model.player.Player p)) {
            throw new fastrsc.server.Unreachable("content changes the appearance of players only (UpdateFlags.java:71-73)");
        }
        p.appearanceChanged = b;
    }

    public boolean hasAppearanceChanged() {
        if (!(mob instanceof fastrsc.server.model.player.Player p)) {
            throw new fastrsc.server.Unreachable("content changes the appearance of players only (UpdateFlags.java:71-73)");
        }
        return p.appearanceChanged;
    }

    /** UpdateFlags.java:118-120: a player's, the engine's {@code hpUpdate} (its server index). */
    public void setHpUpdate(HpUpdate update) {
        if (!(mob instanceof fastrsc.server.model.player.Player p) || update.mob().engineMob() != mob) {
            throw new fastrsc.server.Unreachable("content sets an HP update only on the player it is of (Eating.java:227)");
        }
        p.hpUpdate = update.index();
    }

    /**
     * UpdateFlags.java:77-79: a second line in a tick replaces the first; null takes the line back. A plugin's line is
     * said, not typed, but for one in the form a staff member's {@code ::say} as a player makes (ChatMessage.java:36-41,
     * Admins.java:2220). The commands that put words over a head take the line back in the same call
     * (Admins.java:2220-2229, 2557-2562, Event.java:678-680), so the tick's cleanup, where the world feed reads it, never
     * sees one.
     */
    public void setChatMessage(ChatMessage message) {
        if (message == null) {
            mob.chat = null;
            return;
        }
        Mob recipient = message.getRecipient();
        mob.chat = new fastrsc.server.model.Mob.ChatLine(message.getMessageString(), recipient == null ? null : recipient.engineMob(),
                message.getMuted(), message.typed());
    }

    /** UpdateFlags.java:141-143. */
    public boolean hasChatMessage() {
        return mob.chat != null;
    }

    /** UpdateFlags.java:81-83. */
    public void setPluginChatMessage(boolean pcm) {
        mob.pluginChat = pcm;
    }

    /**
     * UpdateFlags.java:85-87: a second splat in a tick replaces the first. The engine's flag is the damage alone, which the
     * update writes as a byte with the mob's index and hits as they stand then, as upstream's update reads its
     * {@code Damage} (GameStateUpdater.java:525-531, :804-811). A damage below 0 is shown as it is: {@code ::hp} raising
     * the hits sets one (Admins.java:1370).
     */
    public void setDamage(Damage damage) {
        if (damage.mob().engineMob() != mob) {
            throw new fastrsc.server.Unreachable("content sets a damage update only on the mob it names (UpdateFlags.java:85-87)");
        }
        mob.damageUpdate = damage.getDamage();
    }
}
