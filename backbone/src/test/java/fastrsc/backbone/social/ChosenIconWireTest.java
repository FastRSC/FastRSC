package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.social.ClanOp;
import fastrsc.server.social.Notice;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The icon a player chose ({@code ::set_icon}) crosses the bus with its clan join, its clan line and its global line,
 * after every field an older jar reads, which reads the message as before; one of an older jar's reads with none (-1).
 */
class ChosenIconWireTest {

    @Test
    void a_clan_join_and_line_carry_the_chosen_icon_across_two_jar_versions() {
        for (List<ClanOp> pair : List.<List<ClanOp>>of(List.of(new ClanOp.Join(3, "Ann", 1, 7), new ClanOp.Join(3, "Ann", 1, -1)),
                List.of(new ClanOp.Chat(3, "Ann", 1, 7, "hello"), new ClanOp.Chat(3, "Ann", 1, -1, "hello")))) {
            Wire.ClanMessage m = new Wire.ClanMessage(pair.get(0), true, 3, 9);
            byte[] bytes = Wire.clan(m);
            assertEquals(m, Wire.clan(bytes));
            assertEquals(new Wire.ClanMessage(pair.get(1), true, 3, 9), Wire.clan(Arrays.copyOf(bytes, bytes.length - 4)),
                    "an older jar's " + pair.get(0));
        }
        Wire.ClanMessage leave = new Wire.ClanMessage(new ClanOp.Leave(3, "Ann"), true, 3, 10);
        assertEquals(leave, Wire.clan(Wire.clan(leave)), "an op with no icon, as before");
    }

    @Test
    void a_global_line_carries_the_chosen_icon_across_two_jar_versions() {
        Notice.GlobalMessage gm = new Notice.GlobalMessage(Notice.Channel.GLOBAL, 42, "Ann", 1, 7, "hello", false);
        byte[] bytes = Wire.notice(0, gm);
        assertEquals(gm, Wire.notice(bytes));
        assertEquals(new Notice.GlobalMessage(Notice.Channel.GLOBAL, 42, "Ann", 1, -1, "hello", false),
                Wire.notice(Arrays.copyOf(bytes, bytes.length - 4)), "an older jar's");
    }
}
