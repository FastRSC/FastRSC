package fastrsc.content.api.model;

import fastrsc.content.api.model.entity.player.Player;

/** Upstream's {@code GlobalMessage} (com/openrsc/server/model/GlobalMessage.java): a line for the global-message phase and its sender. */
public class GlobalMessage {

    private final Player player;
    private final String message;

    public GlobalMessage(Player player, String message) {
        this.player = player;
        this.message = message;
    }

    public Player getPlayer() {
        return player;
    }

    public String getMessage() {
        return message;
    }
}
