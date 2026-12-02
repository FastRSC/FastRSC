package fastrsc.content.api.content.achievement;

import fastrsc.content.api.model.entity.Entity;
import fastrsc.content.api.model.entity.player.Player;
import java.util.ArrayList;

/**
 * Upstream's {@code AchievementSystem} (content/achievement/AchievementSystem.java). Its tasks load
 * from the database in {@code load}, which the server never calls: the call is commented out
 * (Server.java:427-429), so the list stays empty.
 */
public class AchievementSystem {

    /** AchievementSystem.java:48-82: nothing is loaded, so nothing is available. */
    public ArrayList<Achievement> getAvailableQuestsForEntity(Player player, Entity e) {
        return new ArrayList<>();
    }
}
