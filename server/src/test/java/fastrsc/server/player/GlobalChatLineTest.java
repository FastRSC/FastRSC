package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * A global line as each reader is sent it ({@code World.formatGlobalQuestMessage}, reference World.java:1142-1177): the
 * same text a reader at a time gives, made once a colour, not once a reader.
 */
class GlobalChatLineTest {

    /** Upstream's line, made for one reader. */
    private static String upstream(Player sender, String message, Player to) {
        String colour = to.cache.containsKey("global_message_color") ? (String) to.cache.get("global_message_color") : "@cya@";
        StringBuilder s = new StringBuilder(colour).append("Global$");
        int group = sender.groupId;
        String prefix = switch (group) {
            case 0, 1 -> "Admin";
            case 2, 3 -> "Mod";
            case 5, 7 -> "Event";
            case 8 -> "Pmod";
            default -> "";
        };
        if (!prefix.isEmpty()) {
            s.append("@ora@[").append(group == 8 ? "@whi@" : "@yel@").append(prefix).append("@ora@]");
        } else {
            s.append("@ora@");
        }
        s.append("[@gre@").append(sender.username).append("@ora@]: ").append(colour);
        return s.append(message.replaceAll("~...~", "")).toString();
    }

    @Test
    void every_reader_is_sent_upstreams_line_and_a_line_is_made_once_a_colour() {
        SplittableRandom r = new SplittableRandom(9);
        String[] colours = {null, "@red@", "@gre@", "@yel@"};
        List<Player> readers = new ArrayList<>();
        for (int i = 0; i < 2_000; i++) {
            Player p = new Player("r" + i, i + 1, 18, 0);
            // Most readers keep the default colour, as on a live world.
            String c = colours[r.nextInt(20) == 0 ? 1 + r.nextInt(3) : 0];
            if (c != null) {
                p.cache.put("global_message_color", c);
            }
            readers.add(p);
        }
        for (int round = 0; round < 50; round++) {
            Player sender = new Player("s" + round, 10_000 + round, 18, 0);
            sender.groupId = r.nextInt(11);
            String message = "hi ~abc~ there ~x~ " + round + " ~~~~~ " + "x".repeat(r.nextInt(2_000));
            GlobalChat.Quest quest = new GlobalChat.Quest(new GlobalChat.GlobalMessage(sender, message, false, false));
            int changes = 0;
            String last = null;
            for (Player to : readers) {
                Object c = to.cache.get("global_message_color");
                if (!java.util.Objects.equals(c == null ? "@cya@" : c, last)) {
                    changes++;
                    last = c == null ? "@cya@" : (String) c;
                }
                assertEquals(upstream(sender, message, to), quest.line(to), "round " + round + ", reader " + to.username);
            }
            assertEquals(changes, quest.made);
            assertTrue(quest.made < readers.size() / 5, quest.made + " lines made for " + readers.size() + " readers");
        }
    }
}
