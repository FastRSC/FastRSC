package fastrsc.content.api.model.entity.player;

import fastrsc.content.api.model.PlayerAppearance;

/** Upstream's {@code PlayerSettings} (model/entity/player/PlayerSettings.java), for one player. */
public final class PlayerSettings {

    private final Player player;

    public PlayerSettings(Player player) {
        this.player = player;
    }

    /** PlayerSettings.java:111-113: the engine player's appearance, as its fields and impersonation hold it. */
    public PlayerAppearance getAppearance() {
        return PlayerAppearance.of(player.engine());
    }

    public static final int PRIVACY_BLOCK_PRIVATE_MESSAGES = 1;

    /** PlayerSettings.java:23-29. */
    private static final String[] BLOCK_ALL_CACHES = {
        "setting_block_all_chat", "setting_block_all_private", "setting_block_all_trade", "setting_block_all_duel",
        "setting_hide_all_status"
    };

    /**
     * PlayerSettings.java:70-84: a custom client's setting as the engine player holds it; an authentic client's none (0),
     * else all (2) when its block-all flag is set and non-friends (1) when not.
     */
    public byte getPrivacySetting(int i, boolean customClient) {
        int stored = player.engine().privacy[i];
        if (customClient || stored == 0) {
            return (byte) stored;
        }
        return (byte) (player.getCache().hasKey(BLOCK_ALL_CACHES[i]) && player.getCache().getBoolean(BLOCK_ALL_CACHES[i]) ? 2 : 1);
    }

    /**
     * PlayerSettings.java:115-117: the appearance replaced, which players see at its next appearance update and
     * which the save writes.
     */
    public void setAppearance(PlayerAppearance pa) {
        pa.applyTo(player.engine());
    }

    /** PlayerSettings.java:148-165. */
    public void toggleBlockChat(Player player) {
        toggleBlock(player, 0, "You will now see all chat messages", "You will no longer see any chat messages from players");
    }

    /** PlayerSettings.java:167-184. */
    public void toggleBlockPrivate(Player player) {
        toggleBlock(player, 1, "You will now see all private messages", "You will no longer see any private messages from players");
    }

    /** PlayerSettings.java:186-203. */
    public void toggleBlockTrade(Player player) {
        toggleBlock(player, 2, "You will now receive trade requests", "You will no longer receive trade requests from players");
    }

    /** PlayerSettings.java:205-226: on a members world only. */
    public void toggleBlockDuel(Player player) {
        if (!player.getWorld().getServer().getConfig().MEMBER_WORLD) {
            player.playerServerMessage(fastrsc.content.api.util.rsc.MessageType.QUEST, "Please log into a members world to do this toggle");
            return;
        }
        toggleBlock(player, 3, "You will now receive duel requests", "You will no longer receive duel requests from players");
    }

    /**
     * The four toggles' shared body: blocking all is read from the block-all cache key, or without one from the setting;
     * the player told of the change, then the setting set to all or none ({@code setPrivacySetting}, the engine's) and the
     * client sent the settings.
     */
    private static void toggleBlock(Player player, int i, String lifted, String set) {
        String cacheName = BLOCK_ALL_CACHES[i];
        boolean currentSetting;
        if (!player.getCache().hasKey(cacheName)) {
            currentSetting = player.engine().privacy[i] == BlockingMode.All.id();
        } else {
            currentSetting = player.getCache().getBoolean(cacheName);
        }
        player.playerServerMessage(fastrsc.content.api.util.rsc.MessageType.QUEST, currentSetting ? lifted : set);
        currentSetting = !currentSetting;
        fastrsc.server.login.WorldEntry entry = player.getWorld().handlers().entry();
        entry.setPrivacySetting(player.engine(), i, currentSetting ? BlockingMode.All.id() : BlockingMode.None.id());
        entry.sendPrivacySettings(player.engine());
    }

    public enum BlockingMode {
    
        None(0), NonFriends(1), All(2);
    
        private int mode;
    
        BlockingMode(int mode) {
            this.mode = mode;
        }
    
        public int id() {
            return this.mode;
        }
    }
}
