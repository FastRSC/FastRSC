package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The word filter's leet spellings: upstream's 24 regular-expression passes (MessageFilter.java:363-394) give what the
 * literal passes give, and (in the soak tier) a long line costs a pass over it, not 24 compiled patterns per bad word.
 */
class WordFilterCostTest {

    /** Upstream's passes as it writes them. */
    private static String upstream(String message) {
        return message.toLowerCase()
                .replaceAll("13", " b")
                .replaceAll("\\(\\)", "o ")
                .replaceAll("\\)\\(", "x ")
                .replaceAll("ph", " f")
                .replaceAll("vv", "w ")
                .replaceAll("3", "e")
                .replaceAll("7", "t")
                .replaceAll("4", "a")
                .replaceAll("@", "a")
                .replaceAll("0", "o")
                .replaceAll("y", "i")
                .replaceAll("l", "i")
                .replaceAll("j", "i")
                .replaceAll("!", "i")
                .replaceAll(":", "i")
                .replaceAll(";", "i")
                .replaceAll("5", "s")
                .replaceAll("z", "s")
                .replaceAll("\\$", "s")
                .replaceAll("1", "i")
                .replaceAll("\\(", "c")
                .replaceAll("v", "u")
                .replaceAll("9", "g")
                .replaceAll("6", "g");
    }

    @Test
    void the_literal_passes_spell_every_line_as_upstreams_patterns_do() {
        String alphabet = "13()phvVPH3740@yYlLjJ!:;5zZ$9 6abcxwXİıßÉe*~";
        SplittableRandom r = new SplittableRandom(5);
        for (int n = 0; n < 200_000; n++) {
            StringBuilder b = new StringBuilder();
            for (int i = r.nextInt(40); i > 0; i--) {
                b.append(alphabet.charAt(r.nextInt(alphabet.length())));
            }
            String line = b.toString();
            assertEquals(upstream(line), WordFilter.de1337(line), line);
        }
    }

    /** Its cost on the machine it runs on, in the soak tier: the quick and main checks' runners share their cores. */
    @Tag("soak")
    static final class Bench {

        @Test
        void a_long_line_against_many_bad_words_costs_a_few_passes_over_it() throws Exception {
            GameWorld world = TestWorld.of("uranium.conf", java.util.Map.of("server_sided_word_filtering", "true"));
            WordFilter filter = new WordFilter(TestWorld.dataRoot(), world.config, line -> {}, fastrsc.server.ops.EventSink.NONE);
            for (int i = 0; i < 200; i++) {
                filter.add(WordFilter.Kind.BAD, "qx" + Integer.toString(i * 7919, 36) + "zq");
            }
            Player p = TestWorld.player(world, "talker", 1, 120, 648);
            StringBuilder b = new StringBuilder();
            while (b.length() < 2_000) {
                b.append("H3ll0 th3r3 ph()nes 1337 vv0rld! ");
            }
            String line = b.substring(0, 2_000);
            assertEquals(upstream(line), WordFilter.de1337(line));
            long t0 = System.nanoTime();
            for (int i = 0; i < 2_000; i++) {
                filter.filter(p, line, "chat");
            }
            long ms = (System.nanoTime() - t0) / 1_000_000;
            System.out.println("2,000 lines of 2,000 characters against 200 bad words: " + ms + " ms");
            // Upstream's spelling of the line once per bad word is 24 compiled patterns over 2,000 characters, 200 times a line.
            assertTrue(ms < 20_000, ms + " ms");
        }
    }
}
