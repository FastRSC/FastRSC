package openrsc.bot.api;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import org.junit.jupiter.api.Test;

class RetreatLineTest {

    private static final String NEEDLE = "your opponent is retreating";

    @Test
    void aRetreatLineIsFoundAsLoweringItWouldFindIt() {
        for (String text : corpus()) {
            assertEquals(
                    text.toLowerCase(Locale.ROOT).contains(NEEDLE),
                    MutableGameState.containsLowered(text, NEEDLE),
                    text);
        }
    }

    private static List<String> corpus() {
        List<String> lines = new ArrayList<>(List.of(
                "",
                "Your opponent is retreating",
                "@red@YOUR OPPONENT IS RETREATING!",
                "Your opponent is retreatin",
                "Your opponent İs retreatİng",
                "Your opponent ıs retreating",
                "Your ſopponent is retreating",
                "Your opponent is retreatİ",
                "xYour opponent is Your opponent is retreating"));
        Random rnd = new Random(11);
        String upper = NEEDLE.toUpperCase(Locale.ROOT);
        String odd = "İıKſÅ@ ";
        for (int i = 0; i < 2_000; i++) {
            StringBuilder b = new StringBuilder();
            for (int c = 0; c < NEEDLE.length(); c++) {
                int pick = rnd.nextInt(20);
                b.append(
                        pick == 0
                                ? odd.charAt(rnd.nextInt(odd.length()))
                                : pick < 10 ? NEEDLE.charAt(c) : upper.charAt(c));
            }
            lines.add(rnd.nextBoolean() ? "@yel@" + b : b.toString());
        }
        return lines;
    }
}
