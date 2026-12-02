package fastrsc.tools.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SourcesTest {

    @TempDir
    Path upstream;

    private Sources read() throws IOException {
        Path plugins = upstream.resolve("server/plugins/com/openrsc/server/plugins/authentic");
        Files.createDirectories(plugins);
        Files.createDirectories(upstream.resolve("server/src/com/openrsc/server"));
        Files.createDirectories(upstream.resolve("server/conf/server/defs/extras"));
        Path languages = Files.createDirectories(upstream.resolve("server/conf/server/languages"));
        Files.writeString(languages.resolve("AuthenticMessages_en_UK.properties"), "Key=3;From the file\n");
        Files.writeString(upstream.resolve("server/conf/server/defs/extras/NpcCerters.xml"),
            "<a>\n<fromCertOpt>Raw bass</fromCertOpt>\n</a>\n");
        Files.writeString(plugins.resolve("Quest.java"), """
            import static com.openrsc.server.plugins.Functions.*;
            class Quest {
                void run(Player player, Npc n, int x, boolean a) {
                    mes("A quest line");
                    player.message("A game line");
                    mes(n, "A game line through mes");
                    npcsay(player, n, "An npc line");
                    multi(player, n, "First option", "Second option");
                    player.message("You get " + x + " coins today");
                    player.message("Joined " + "together");
                    player.message("You need " + (a ? "an" : "a") + " axe to do that");
                    player.playerServerMessage(MessageType.QUEST, String.format("You have %d slots free", x));
                    // player.message("A commented line");
                }
            }
            """);
        Files.writeString(plugins.resolve("Script.java"), """
            import static com.openrsc.server.plugins.RuneScript.*;
            class Script {
                void run() {
                    mes("A runescript line");
                }
            }
            """);
        return Sources.read(upstream);
    }

    private static Sources.Channel channel(Sources s, String text) {
        List<Sources.Lit> lits = s.exact(text);
        assertEquals(1, lits.size(), text);
        return lits.getFirst().site().channel();
    }

    @Test
    void routesLiteralsByTheirCall() throws IOException {
        Sources s = read();
        assertEquals(Sources.Channel.QUEST, channel(s, "A quest line"));
        assertEquals(Sources.Channel.GAME, channel(s, "A game line"));
        assertEquals(Sources.Channel.GAME, channel(s, "A game line through mes"));
        assertEquals(Sources.Channel.NPC, channel(s, "An npc line"));
        assertEquals(Sources.Channel.MENU, channel(s, "Second option"));
        assertEquals(Sources.Channel.GAME, channel(s, "A runescript line"));
        assertEquals(Sources.Channel.MENU, channel(s, "Raw bass"));
        assertEquals("mez", s.exact("From the file").getFirst().site().call());
        assertTrue(s.exact("A commented line").isEmpty());
    }

    @Test
    void keepsConcatenationsAsShapesAndJoinedLiterals() throws IOException {
        Sources s = read();
        assertEquals(Sources.Channel.GAME, channel(s, "Joined together"));
        assertTrue(s.exact("Joined together").getFirst().joined());
        assertEquals(1, s.shapesMatching("You get 12 coins today").size());
        assertEquals(1, s.exact("You need an axe to do that").size());
        assertEquals(1, s.exact("You need a axe to do that").size());
        List<Sources.Shape> formatted = s.shapesMatching("You have 7 slots free");
        assertEquals(1, formatted.size());
        assertEquals(Sources.Channel.QUEST, formatted.getFirst().site().channel());
        assertFalse(s.shapesMatchingLoose("you get 12 COINS today!").isEmpty());
    }

    @Test
    void timesAreFramesAtFiftyASecond() {
        assertEquals("0:00:00.00", Proof.time(0));
        assertEquals("1:01:01.02", Proof.time(50 * 3661 + 1));
    }
}
