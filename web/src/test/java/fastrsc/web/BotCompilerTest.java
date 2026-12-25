package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.backbone.admin.HostedRefused;
import org.junit.jupiter.api.Test;

class BotCompilerTest {

    /** A script's IR past 4 MiB of UTF-8 is refused as 413 {@code too_big}; one of 4 MiB is kept. */
    @Test
    void an_ir_past_its_bound_is_refused() {
        String fits = "x".repeat(4 << 20);
        assertSame(fits, BotCompiler.irWithin(fits));
        String wide = "\u00e9".repeat(2 << 20);
        assertSame(wide, BotCompiler.irWithin(wide), "two bytes a character");
        for (String over : new String[] {fits + "x", wide + "x", "\u00e9".repeat((2 << 20) - 1) + "\u20ac"}) {
            HostedRefused e = assertThrows(HostedRefused.class, () -> BotCompiler.irWithin(over));
            assertEquals(413, e.status());
            assertEquals(HostedRefused.TOO_BIG, e.error());
            assertEquals("the script compiles to more than 4194304 bytes", e.getMessage());
        }
    }
}
