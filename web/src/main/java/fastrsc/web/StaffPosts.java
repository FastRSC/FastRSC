package fastrsc.web;

import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.server.ops.DiscordWebhooks;
import fastrsc.server.ops.OpsEvent;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

/**
 * The staff Discord channel's lines of what staff change on the website, as the in-game staff commands post theirs
 * ({@code DiscordWebhooks}, the staff commands' webhook): each realm's first world's conf, where it wants the staff
 * commands' webhook, names one, each webhook posted to once. Only changes are posted, never a lookup. None until the
 * deployment is opened, and none where no conf wants the webhook.
 */
final class StaffPosts implements AutoCloseable {

    /** The name a line gives as its world. */
    static final String WORLD = "Website";

    private final Consumer<String> log;
    private volatile List<DiscordWebhooks> sinks = List.of();

    StaffPosts(Consumer<String> log) {
        this.log = log;
    }

    /** The webhooks of {@code op}'s realms' confs. */
    synchronized void opened(Operator op) {
        List<DiscordWebhooks> made = new ArrayList<>();
        for (Map.Entry<String, Path> url : op.staffCommandsWebhooks(line -> log.accept("staff posts: " + line)).entrySet()) {
            made.add(DiscordWebhooks.staffCommands(url.getKey(), WORLD, url.getValue(), log));
        }
        List<DiscordWebhooks> old = sinks;
        sinks = List.copyOf(made);
        old.forEach(DiscordWebhooks::close);
    }

    /** {@code text}, what {@code staff} changed, posted as a staff line. */
    void changed(StaffActor staff, String text) {
        changed(staff.name(), staff.group(), text);
    }

    /** {@code text}, what the staff member {@code name} of {@code group} changed, posted as a staff line. */
    void changed(String name, int group, String text) {
        OpsEvent e = new OpsEvent.StaffAction(Instant.now(), WORLD, group, name, text);
        for (DiscordWebhooks s : sinks) {
            s.accept(e);
        }
    }

    @Override
    public synchronized void close() {
        sinks.forEach(DiscordWebhooks::close);
        sinks = List.of();
    }
}
