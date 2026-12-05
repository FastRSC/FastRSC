package fastrsc.server.player;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;

/**
 * A PK skull: {@code Player.setSkulledOn}, {@code addSkull} and {@code removeSkull} (Player.java:2890-2900,
 * :740-761, :2570-2577). The skull is the "Player Add Skull" event, which takes it off when it runs.
 */
public final class Skulls {

    /** Twenty minutes, in milliseconds of the authentic clock, unscaled. */
    private static final long SKULL_MS = 1200000;

    private Skulls() {}

    /**
     * {@code setSkulledOn}: the victim notes the attack; the attacker is skulled unless the victim attacked
     * it within twenty minutes; the victim's appearance counts as changed.
     */
    public static void setSkulledOn(GameWorld world, Player attacker, Player victim) {
        victim.attackedBy.put(attacker.usernameHash, world.gameTime());
        long last = attacker.attackedBy.getOrDefault(victim.usernameHash, 0L);
        if (world.gameTime() - last > SKULL_MS) {
            addSkull(world, attacker, SKULL_MS);
            attacker.cache.put("skull_remaining", SKULL_MS);
            // Upstream stores the time less the victim's last attack, 0 for none (Player.java:2896): the time a skull
            // was taken where the victim never attacked, a stored stamp on the wall clock; otherwise the time since that
            // attack, a duration on the game clock it was measured on.
            attacker.cache.put("last_skull", last == 0 ? world.wallTime() : world.gameTime() - last);
        }
        victim.appearanceChanged = true;
    }

    /**
     * {@code addSkull}: a skull already worn keeps its event; a new one changes the appearance. The party is told
     * either way, and again as the skull comes off (Player.java:745-750, :756-760).
     */
    public static void addSkull(GameWorld world, Player p, long timeLeftMs) {
        if (p.skullEvent == null) {
            // A DelayedEvent's milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
            long ticks = (int) Math.ceil((double) timeLeftMs / (double) world.gameTick);
            p.skullEvent = new GameEvent(p, "Player Add Skull", GameEvent.Dedup.ALLOW_MULTIPLE, ticks) {
                @Override
                protected void run() {
                    removeSkull(p);
                    Parties.update(world, p);
                }
            };
            world.events.add(p.skullEvent);
            p.appearanceChanged = true;
        }
        Parties.update(world, p);
    }

    /** {@code removeSkull}: the event stopped, the saved time gone, the appearance changed either way. */
    public static void removeSkull(Player p) {
        if (p.skullEvent != null) {
            p.skullEvent.stop();
            p.skullEvent = null;
        }
        p.cache.remove("skull_remaining");
        p.appearanceChanged = true;
    }
}
