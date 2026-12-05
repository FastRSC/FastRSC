package fastrsc.tools.deviations;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The bot column read from a register and rendered in the summary, the group's table and the deviation's entry. */
class RenderTest {

    private static String line(String id, String bot) {
        return String.join("\t", id, "Title " + id, "up", "fr", "dupe", "lead", "none: n/a", "no evidence", "none", "none",
            "none", bot);
    }

    @Test
    void theBotCellIsReadAsItsTagAndItsNote(@TempDir Path dir) throws IOException {
        Path tsv = dir.resolve("deviations.tsv");
        Files.writeString(tsv, String.join("\n", String.join("\t", Register.COLUMNS),
            line("U1", "plans: the mining table, 128ths"), line("U2", "none: a save")) + "\n", StandardCharsets.UTF_8);
        List<Register.Row> rows = Register.read(tsv);
        assertEquals("plans", rows.get(0).botTag());
        assertEquals("the mining table, 128ths", rows.get(0).botNote());
        assertEquals("none", rows.get(1).botTag());
    }

    @Test
    void aRowWithoutTheBotCellIsRefused(@TempDir Path dir) throws IOException {
        Path tsv = dir.resolve("deviations.tsv");
        String old = line("U1", "x").substring(0, line("U1", "x").lastIndexOf('\t'));
        Files.writeString(tsv, String.join("\t", Register.COLUMNS) + "\n" + old + "\n", StandardCharsets.UTF_8);
        IOException e = assertThrows(IOException.class, () -> Register.read(tsv));
        assertTrue(e.getMessage().contains("11 cells, not 12"), e.getMessage());
    }

    @Test
    void theBotTagIsCountedTabledAndGivenWithItsNote(@TempDir Path dir) throws IOException {
        Path tsv = dir.resolve("deviations.tsv");
        Files.writeString(tsv, String.join("\n", String.join("\t", Register.COLUMNS),
            line("U1", "plans: the mining table, 128ths"), line("U2", "none: a save")) + "\n", StandardCharsets.UTF_8);
        String out = Render.render(Register.read(tsv), "{{summary}}\n\n{{body}}");
        assertTrue(out.contains("| plans | 1 |"), out);
        assertTrue(out.contains("| none | 1 |"), out);
        assertTrue(out.contains("**Bot plans:** [U1](#u1-title-u1)."), out);
        assertTrue(!out.contains("**Bot none:**"), out);
        assertTrue(out.contains("| lead | no evidence | plans |"), out);
        assertTrue(out.contains("- **Bot (plans):** the mining table, 128ths\n"), out);
    }
}
