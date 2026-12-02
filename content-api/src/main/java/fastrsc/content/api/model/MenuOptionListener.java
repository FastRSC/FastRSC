package fastrsc.content.api.model;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.model.player.MenuHandler;

/**
 * Upstream's {@code MenuOptionListener} (model/MenuOptionListener.java): the options of an open menu,
 * as the engine's reply handler sees it.
 */
public final class MenuOptionListener implements MenuHandler {

    private final String[] options;
    private Player owner;

    public MenuOptionListener(String[] options) {
        this.options = options;
    }

    @Override
    public String[] getOptions() {
        return options;
    }

    /** MenuOptionListener.java:22-27: null off the list. */
    @Override
    public String getOption(int index) {
        if (index < 0 || index >= options.length) {
            return null;
        }
        return options[index];
    }

    /** MenuOptionListener.java:36-38: the reply is only recorded; the plugin's poll reads it. */
    @Override
    public void handleReply(int option, String reply) {
        owner.setOption(option);
    }

    public void setOwner(Player owner) {
        this.owner = owner;
    }
}
