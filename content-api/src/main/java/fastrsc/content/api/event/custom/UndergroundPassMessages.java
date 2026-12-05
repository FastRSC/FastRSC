package fastrsc.content.api.event.custom;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code UndergroundPassMessages} (com/openrsc/server/event/custom/UndergroundPassMessages.java):
 * once, after the delay, one of Iban's whispers or none. A world event (no owner) that names its player. The
 * draw is on (underground-pass-messages, the player), as the reference scopes it (reference
 * UndergroundPassMessages.java:28-31, {@code Rng.scope(Streams.UNDERGROUND_PASS_MESSAGES, player)}).
 */
public class UndergroundPassMessages extends DelayedEvent {

    private final Player player;


    /** UndergroundPassMessages.java:18-21. */
    public UndergroundPassMessages(World world, Player player, int delay) {
        super(world, null, delay, "Underground Pass Messages");
        this.player = player;
    }

    /** UndergroundPassMessages.java:23-40. */
    @Override
    public void run() {
        int random = getWorld().engine().streams.stream("underground-pass-messages", player.getUsernameHash()).nextInt(6);
        if (random == 0) {
            player.message("@red@iban will save you....he'll save us all");
        } else if (random == 1) {
            player.message("@red@join us...join us...embrace the mysery");
        } else if (random == 2 && player.getQuestStage(Quests.UNDERGROUND_PASS) >= 4) {
            player.message("@red@I see you adventurer...you can't hide");
        } else if (random == 3 && player.getQuestStage(Quests.UNDERGROUND_PASS) >= 4) {
            player.message("@red@Come taste the pleasure of evil");
        } else if (random == 4 && player.getQuestStage(Quests.UNDERGROUND_PASS) >= 4) {
            player.message("@red@Death is only the beginning");
        } else if (random == 5) {
            stop();
        }
        stop();
    }
}
