package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.lang.reflect.Field;
import org.junit.jupiter.api.Test;

/** The chat cipher codes every one of the 256 bytes it is handed and reads each back. */
class ChatCipherTest {

    /** Each byte's character as {@code toByte} maps it: Latin-1 itself, 128-159 the Windows-1252 specials. */
    private static final String SPECIAL_ROW = "€\u0000‚ƒ„…†‡ˆ‰Š‹Œ\u0000Ž\u0000\u0000‘’“”•–—˜™š›œ\u0000žŸ";

    @Test
    void the_table_has_a_code_length_for_every_byte() throws ReflectiveOperationException {
        Field init = ChatCipher.class.getDeclaredField("INIT");
        init.setAccessible(true);
        assertEquals(256, ((byte[]) init.get(null)).length);
    }

    /** A custom or web client's plain text is coded for the 235 clients, so any Latin-1 character can come in. */
    @Test
    void every_character_a_message_can_carry_is_coded_and_read_back() {
        for (int b = 1; b < 256; b++) {
            char c = b >= 128 && b < 160 ? SPECIAL_ROW.charAt(b - 128) : (char) b;
            if (c == 0) {
                continue;
            }
            String line = "a" + c + "b";
            assertEquals(line, ChatCipher.decode(ChatCipher.encode(line)), "byte " + b);
        }
    }
}
