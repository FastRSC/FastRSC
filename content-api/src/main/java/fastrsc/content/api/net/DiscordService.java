package fastrsc.content.api.net;

import fastrsc.content.api.Server;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.util.MessageFilterType;
import fastrsc.server.ops.EventSink;
import fastrsc.server.ops.OpsEvent;
import java.time.Instant;
import java.util.function.Supplier;

/**
 * Upstream's {@code DiscordService} (com/openrsc/server/net/DiscordService.java) as ported content calls it: each call
 * made into an {@link OpsEvent} for the world's {@link EventSink}, which posts it to Discord's webhooks where the conf
 * wants them ({@code fastrsc.server.ops.DiscordWebhooks}). A world has one only when its conf wants a webhook or the bot
 * (Server.java:276-285), so content's {@code getDiscordService() != null} reads as upstream's.
 */
public class DiscordService {

    private final Server server;
    private final Supplier<EventSink> sink;

    public DiscordService(Server server, Supplier<EventSink> sink) {
        this.server = server;
        this.sink = sink;
    }

    private String world() {
        return server.getConfig().SERVER_NAME;
    }

    /** DiscordService.java:350-360: the bot's chat channel. */
    public void sendMessage(String message) {
        sink.get().accept(new OpsEvent.CrossChat(Instant.now(), world(), message));
    }

    /** DiscordService.java:471-501. */
    public void staffActionLog(Player player, String message) {
        sink.get().accept(new OpsEvent.StaffAction(Instant.now(), world(), player.getGroupID(), player.getUsername(), message));
    }

    /** DiscordService.java:529-540. */
    public void errorLogStackTrace(Exception ex) {
        sink.get().accept(new OpsEvent.Failure(Instant.now(), world(), ex));
    }

    /**
     * DiscordService.java:548-550. The event handler's profile it adds with {@code showEventData} is the core's tick
     * monitor's; content never asks for it (Development.java:209).
     */
    public void monitoringSendServerBehind(String message, boolean showEventData) {
        if (showEventData) {
            throw new fastrsc.server.Unreachable("content sends a monitoring line without the event handler's profile (Development.java:209)");
        }
        sink.get().accept(new OpsEvent.Monitoring(Instant.now(), world(), message));
    }

    /** DiscordService.java:879-937. */
    public void reportNaughtyWordChangedToDiscord(Player sender, String word, int wordType, boolean added) {
        String list = wordType == MessageFilterType.goodword ? "goodword" : wordType == MessageFilterType.badword ? "badword" : "alertword";
        sink.get().accept(new OpsEvent.FilterWordChanged(Instant.now(), world(), sender.getUsername(), list, word, added));
    }

    /** DiscordService.java:977-1005: only where chat is filtered. */
    public void reportSpaceFilteringConfigChangeToDiscord(Player sender) {
        if (server.getConfig().SERVER_SIDED_WORD_FILTERING) {
            sink.get().accept(new OpsEvent.SpaceFilteringChanged(Instant.now(), world(), sender.getUsername(),
                    server.getConfig().SERVER_SIDED_WORD_SPACE_FILTERING));
        }
    }

    /** DiscordService.java:1007-1035: only where chat is filtered. */
    public void reportBabyModeChangeToDiscord(Player sender) {
        if (server.getConfig().SERVER_SIDED_WORD_FILTERING) {
            sink.get().accept(new OpsEvent.BabyModeChanged(Instant.now(), world(), sender.getUsername(),
                    server.getConfig().BABY_MODE_LEVEL_THRESHOLD));
        }
    }
}
