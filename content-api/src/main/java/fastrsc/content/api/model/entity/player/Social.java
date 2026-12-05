package fastrsc.content.api.model.entity.player;

import fastrsc.content.api.util.rsc.MessageType;

/**
 * Upstream's {@code Social} (com/openrsc/server/model/entity/player/Social.java), one per player: its lists are the
 * engine player's, which the engine's packets keep; what touches the global friend is built here.
 */
public class Social {


    private final Player owner;

    Social(Player owner) {
        this.owner = owner;
    }

    /**
     * Social.java:141-155: with the global friend, the block lifted, the player told what it may now do, and
     * the friend's update sent ({@code sendFriendUpdate}, ActionSender.java:597-637: online on this world,
     * unless the block is back on), as the engine sends it at login.
     */
    public void addGlobalFriend(Player player, boolean green) {
        if (player.getWorld().getServer().getConfig().WANT_GLOBAL_FRIEND) {
            player.getCache().store("setting_block_global_friend", false);
            if (player.getConfig().GLOBAL_MESSAGE_READING_TOTAL_LEVEL_REQ == player.getConfig().GLOBAL_MESSAGE_TOTAL_LEVEL_REQ) {
                player.playerServerMessage(MessageType.QUEST, (green ? "@gre@" : "@whi@") + "You are now able to see & participate in Global chat features!");
            } else {
                player.playerServerMessage(MessageType.QUEST, (green ? "@gre@" : "@whi@") + "You are now able to read \"Global chat\".");
                player.playerServerMessage(MessageType.QUEST, ("@whi@When you reach a total level of " + player.getConfig().GLOBAL_MESSAGE_TOTAL_LEVEL_REQ
                        + ", you will be able to send messages to global chat as well."));
            }
            player.playerServerMessage(MessageType.QUEST, "@whi@Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.");
            if (!player.getWorld().handlers().entry().blockGlobalFriend(player.engine())) {
                player.send(new fastrsc.server.protocol.Outbound.FriendUpdate("Global$", "", 6,
                        player.getWorld().engine().config.game().serverName(), 0));
            }
        }
    }

    /** Social.java:54-56: the friend list, the engine player's. */
    public boolean isFriendsWith(long usernameHash) {
        return owner.engine().friends.containsKey(usernameHash);
    }

    /** Social.java:58-60: the ignore list, the engine player's. */
    public boolean isIgnoring(long usernameHash) {
        return owner.engine().ignores.contains(usernameHash);
    }

    /**
     * Social.java:168-188: the global friend's block flipped, the player told, and the friend's update sent, which a block
     * now on stops ({@code sendFriendUpdate}, ActionSender.java:597-607).
     */
    public void toggleGlobalFriend(Player player) {
        if (player.getWorld().getServer().getConfig().WANT_GLOBAL_FRIEND) {
            boolean currentSetting;
            if (!player.getCache().hasKey("setting_block_global_friend")) {
                currentSetting = false;
            } else {
                currentSetting = player.getCache().getBoolean("setting_block_global_friend");
            }
            if (currentSetting) {
                player.playerServerMessage(MessageType.QUEST, "You will now be able to see & participate in Global chat features.");
            } else {
                player.playerServerMessage(MessageType.QUEST, "You will no longer see any Global chat.");
                player.playerServerMessage(MessageType.QUEST, "Manually remove the Global$ friend or relog.");
            }
            player.getCache().store("setting_block_global_friend", !currentSetting);
            if (!player.getWorld().handlers().entry().blockGlobalFriend(player.engine())) {
                player.send(new fastrsc.server.protocol.Outbound.FriendUpdate("Global$", "", 6,
                        player.getWorld().engine().config.game().serverName(), 0));
            }
        }
    }

    /**
     * Social.java:206-227: with global chat or the global friend, a player of the reading total is told of
     * {@code ::g}, or given the global friend.
     */
    public void messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat(Player player) {
        if (null == player) {
            return;
        }
        if (!player.getConfig().WANT_GLOBAL_CHAT && !player.getConfig().WANT_GLOBAL_FRIEND) {
            return;
        }
        if (player.getTotalLevel() < player.getConfig().GLOBAL_MESSAGE_READING_TOTAL_LEVEL_REQ) {
            return;
        }
        if (!player.getConfig().WANT_GLOBAL_FRIEND) {
            if (player.getTotalLevel() >= player.getConfig().GLOBAL_MESSAGE_TOTAL_LEVEL_REQ) {
                player.message("@whi@Use the @gre@::g@whi@ command to send a message to everyone on the server.");
            } else if (player.getTotalLevel() >= player.getConfig().GLOBAL_MESSAGE_READING_TOTAL_LEVEL_REQ) {
                player.message("@whi@Once you reach a skill total of " + player.getConfig().GLOBAL_MESSAGE_READING_TOTAL_LEVEL_REQ + ",");
                player.message("you will be able to use the @gre@::g@whi@ command to send a message to everyone on the server.");
            }
            return;
        }
        player.getSocial().addGlobalFriend(player, true);
    }
}
